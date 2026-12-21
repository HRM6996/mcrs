package mcrs.data;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonPrimitive;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.BitSet;
import java.util.EnumSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.Consumer;
import java.util.stream.Collectors;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.core.Registry;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.tags.TagKey;
import net.minecraft.util.RandomSource;
import net.minecraft.util.Util;
import net.minecraft.world.level.BlockGetter;
import net.minecraft.world.level.EmptyBlockGetter;
import net.minecraft.world.level.LevelReader;
import net.minecraft.world.level.ScheduledTickAccess;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.SupportType;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.block.state.properties.Property;
import net.minecraft.world.level.material.Fluid;
import net.minecraft.world.level.material.FluidState;

final class SurvivalRules {
    private static final BlockPos P = SupportDeriver.P;
    private static final Direction[] DIRECTIONS = Direction.values();
    private static final int SELF = 13;
    private static final int CELLS = 27;
    private static final int[] HERE = {0, 0, 0};
    private static final int[] BELOW = {0, -1, 0};
    private static final int[] ABOVE = {0, 1, 0};
    private static final int[][] SIDES = {{0, 0, -1}, {1, 0, 0}, {0, 0, 1}, {-1, 0, 0}};

    record Found(JsonObject filter, String label, String supporting, String tested) {}

    private record Rule(String label, Cond root, List<Integer> representatives) {}

    private final List<BlockState> states = new ArrayList<>();
    private final int air;
    private final Map<String, List<Rule>> rules = new LinkedHashMap<>();

    private SurvivalRules() {
        for (BlockState state : Block.BLOCK_STATE_REGISTRY) {
            states.add(state);
        }
        air = Block.getId(Blocks.AIR.defaultBlockState());
        define("minecraft:sea_pickle", "survival of SUP-PICKLE-001", anyOf(
            sturdy(BELOW, Direction.UP, "not_empty", true),
            sturdy(BELOW, Direction.UP, null, false)
        ));
        define("minecraft:seagrass", "survival of SUP-SEAGRASS-001", seagrass(false));
        define("minecraft:tall_seagrass", "survival of SUP-SEAGRASS-002", seagrass(true));
        define("minecraft:spore_blossom", "survival of SUP-SPORE-001", allOf(
            sturdy(ABOVE, Direction.DOWN, "center", false),
            not(tag(ABOVE, "minecraft:unstable_bottom_center")),
            not(fluid(HERE, "#minecraft:water", Map.of()))
        ));
        define("minecraft:cactus", "survival of SUP-CACTUS-001", cactus());
        define("minecraft:sugar_cane", "survival of SUP-CANE-001", sugarCane());
        define("minecraft:lily_pad", "survival of SUP-LILY-001", allOf(
            anyOf(
                fluid(BELOW, "#minecraft:supports_lily_pad", Map.of("source", "true")),
                tag(BELOW, "minecraft:supports_lily_pad")
            ),
            fluid(HERE, "minecraft:empty", Map.of())
        ));
        define("minecraft:small_dripleaf", "survival of SUP-DRIPLEAF-001", anyOf(
            tag(BELOW, "minecraft:supports_small_dripleaf"),
            allOf(
                fluid(HERE, "minecraft:water", Map.of("source", "true")),
                tag(BELOW, "minecraft:supports_vegetation")
            )
        ));
        define("minecraft:pale_moss_carpet", "survival of SUP-CARPET-003",
            blocks(BELOW, List.of("minecraft:pale_moss_carpet"), Map.of("bottom", "true")));
    }

    static Map<BlockState, Found> derive() {
        return new SurvivalRules().run();
    }

    private Map<BlockState, Found> run() {
        Map<BlockState, Found> found = new ConcurrentHashMap<>();
        long start = System.nanoTime();
        rules.forEach((id, candidates) -> {
            Block block = BuiltInRegistries.BLOCK.stream()
                .filter(candidate -> BuiltInRegistries.BLOCK.getKey(candidate).toString().equals(id))
                .findFirst().orElseThrow();
            block.getStateDefinition().getPossibleStates().parallelStream().forEach(state -> {
                for (Rule rule : candidates) {
                    Found result = verified(state, rule);
                    if (result != null) {
                        found.put(state, result);
                        return;
                    }
                }
            });
            long count = found.keySet().stream().filter(state -> state.getBlock() == block).count();
            System.out.println("  " + id + ": " + count + " of " + block.getStateDefinition().getPossibleStates().size()
                + " states match a survival rule");
        });
        System.out.println("survival rules: " + found.size() + " states in " + (System.nanoTime() - start) / 1_000_000 + " ms");
        return found;
    }

    private Found verified(BlockState subject, Rule rule) {
        Set<Integer> read = new TreeSet<>();
        rule.root().reads(read);
        int[] world = new int[CELLS];
        Arrays.fill(world, air);
        world[SELF] = Block.getId(subject);
        if (!satisfy(rule, world, read)) {
            return null;
        }
        Level level = new Level();
        for (int cell : read) {
            if (cell == SELF) {
                continue;
            }
            int saved = world[cell];
            for (int id = 0; id < states.size(); id++) {
                world[cell] = id;
                if (!agrees(level, subject, rule, world)) {
                    return null;
                }
            }
            world[cell] = saved;
        }
        if (!agrees(level, subject, rule, world)) {
            return null;
        }
        for (int id = 0; id < states.size(); id++) {
            world[SELF] = id;
            if (!agrees(level, subject, rule, world)) {
                return null;
            }
        }
        Set<Direction> tested = tested(level, subject);
        if (tested.isEmpty()) {
            System.out.println("  " + BuiltInRegistries.BLOCK.getKey(subject.getBlock()) + ": no shape update removes it, no component");
            return null;
        }
        Set<Direction> offsets = directionsOf(read);
        JsonObject filter = new JsonObject();
        filter.add("predicate", rule.root().json());
        String testedText = "default";
        if (!tested.equals(offsets)) {
            JsonElement value = testedJson(tested);
            filter.add("tested_directions", value);
            testedText = value.isJsonPrimitive() ? value.getAsString() : names(tested);
        }
        return new Found(filter, rule.label(), supporting(read), testedText);
    }

    private boolean satisfy(Rule rule, int[] world, Set<Integer> read) {
        if (rule.root().eval(world)) {
            return true;
        }
        List<Integer> cells = read.stream().filter(cell -> cell != SELF).toList();
        List<Integer> reps = rule.representatives();
        for (int first : cells) {
            int saved = world[first];
            for (int a : reps) {
                world[first] = a;
                if (rule.root().eval(world)) {
                    return true;
                }
            }
            world[first] = saved;
        }
        for (int i = 0; i < cells.size(); i++) {
            for (int j = i + 1; j < cells.size(); j++) {
                int one = world[cells.get(i)];
                int two = world[cells.get(j)];
                for (int a : reps) {
                    world[cells.get(i)] = a;
                    for (int b : reps) {
                        world[cells.get(j)] = b;
                        if (rule.root().eval(world)) {
                            return true;
                        }
                    }
                }
                world[cells.get(i)] = one;
                world[cells.get(j)] = two;
            }
        }
        return false;
    }

    private boolean agrees(Level level, BlockState subject, Rule rule, int[] world) {
        Boolean game = level.survives(subject, world);
        return game != null && game == rule.root().eval(world);
    }

    private Set<Direction> tested(Level level, BlockState subject) {
        Set<Direction> tested = EnumSet.noneOf(Direction.class);
        int[] world = new int[CELLS];
        Arrays.fill(world, air);
        world[SELF] = Block.getId(subject);
        for (Direction from : DIRECTIONS) {
            Boolean removed = level.removedBy(subject, world, from);
            if (removed != null && removed) {
                tested.add(from);
            }
        }
        return tested;
    }

    private static Set<Direction> directionsOf(Set<Integer> cells) {
        Set<Direction> set = EnumSet.noneOf(Direction.class);
        for (int cell : cells) {
            if (cell == SELF) {
                continue;
            }
            int[] offset = offsetOf(cell);
            Direction direction = null;
            for (Direction candidate : DIRECTIONS) {
                if (candidate.getStepX() == offset[0] && candidate.getStepY() == offset[1] && candidate.getStepZ() == offset[2]) {
                    direction = candidate;
                }
            }
            if (direction == null) {
                return EnumSet.allOf(Direction.class);
            }
            set.add(direction);
        }
        return set;
    }

    private static String supporting(Set<Integer> cells) {
        List<String> parts = new ArrayList<>();
        for (int cell : cells) {
            int[] offset = offsetOf(cell);
            String name = Arrays.toString(offset).replace(" ", "");
            for (Direction direction : DIRECTIONS) {
                if (direction.getStepX() == offset[0] && direction.getStepY() == offset[1] && direction.getStepZ() == offset[2]) {
                    name = direction.getSerializedName();
                }
            }
            if (cell == SELF) {
                name = "self";
            }
            parts.add(name);
        }
        return parts.stream().sorted().collect(Collectors.joining(", "));
    }

    private static int cell(int[] offset) {
        return offset[0] + 1 + 3 * (offset[1] + 1) + 9 * (offset[2] + 1);
    }

    private static int[] offsetOf(int cell) {
        return new int[] {cell % 3 - 1, cell / 3 % 3 - 1, cell / 9 - 1};
    }

    private static JsonElement testedJson(Set<Direction> tested) {
        if (tested.size() == DIRECTIONS.length) {
            return new JsonPrimitive("all");
        }
        JsonArray list = new JsonArray();
        tested.forEach(direction -> list.add(direction.getSerializedName()));
        return list;
    }

    private static String names(Set<Direction> directions) {
        return directions.stream().map(Direction::getSerializedName).collect(Collectors.joining(", "));
    }

    private void define(String block, String label, Cond root) {
        Set<Integer> read = new TreeSet<>();
        root.reads(read);
        List<Leaf> leaves = new ArrayList<>();
        root.leaves(leaves);
        Map<BitSet, Integer> groups = new LinkedHashMap<>();
        for (int id = 0; id < states.size(); id++) {
            BitSet signature = new BitSet();
            for (int i = 0; i < leaves.size(); i++) {
                signature.set(i, leaves.get(i).bits.get(id));
            }
            groups.putIfAbsent(signature, id);
        }
        rules.computeIfAbsent(block, unused -> new ArrayList<>())
            .add(new Rule(label, root, new ArrayList<>(groups.values())));
    }

    private Cond seagrass(boolean tall) {
        List<Cond> parts = new ArrayList<>(List.of(
            sturdy(BELOW, Direction.UP, null, false),
            not(tag(BELOW, "minecraft:cannot_support_seagrass"))
        ));
        if (tall) {
            parts.add(fluid(HERE, "#minecraft:water", Map.of("level", "8")));
        }
        return allOf(parts.toArray(Cond[]::new));
    }

    private Cond cactus() {
        List<Cond> parts = new ArrayList<>();
        for (int[] side : SIDES) {
            parts.add(not(solid(side)));
        }
        for (int[] side : SIDES) {
            parts.add(not(fluid(side, "#minecraft:lava", Map.of())));
        }
        parts.add(anyOf(
            blocks(BELOW, List.of("minecraft:cactus"), Map.of()),
            tag(BELOW, "minecraft:supports_cactus")
        ));
        parts.add(not(blocks(ABOVE, List.of("minecraft:water", "minecraft:lava", "minecraft:bubble_column"), Map.of())));
        return allOf(parts.toArray(Cond[]::new));
    }

    private Cond sugarCane() {
        List<Cond> adjacent = new ArrayList<>();
        for (int[] side : SIDES) {
            int[] beside = {side[0], -1, side[2]};
            adjacent.add(anyOf(
                tag(beside, "minecraft:supports_sugar_cane_adjacently"),
                fluid(beside, "#minecraft:supports_sugar_cane_adjacently", Map.of())
            ));
        }
        return anyOf(
            blocks(BELOW, List.of("minecraft:sugar_cane"), Map.of()),
            allOf(
                tag(BELOW, "minecraft:supports_sugar_cane"),
                anyOf(adjacent.toArray(Cond[]::new))
            )
        );
    }

    private Cond not(Cond inner) {
        return new Not(inner);
    }

    private Cond allOf(Cond... parts) {
        return new Group("all_of", List.of(parts));
    }

    private Cond anyOf(Cond... parts) {
        return new Group("any_of", List.of(parts));
    }

    private Cond sturdy(int[] offset, Direction direction, String faceTest, boolean collision) {
        BitSet bits = new BitSet();
        for (int id = 0; id < states.size(); id++) {
            BlockState state = states.get(id);
            boolean passes;
            if (faceTest != null && faceTest.equals("not_empty")) {
                passes = !state.getCollisionShape(EmptyBlockGetter.INSTANCE, P).getFaceShape(direction).isEmpty();
            } else {
                SupportType type = "center".equals(faceTest) ? SupportType.CENTER : SupportType.FULL;
                passes = state.isFaceSturdy(EmptyBlockGetter.INSTANCE, P, direction, type);
            }
            bits.set(id, passes);
        }
        return new Leaf("has_sturdy_face", offset, bits, json -> {
            json.addProperty("direction", direction.getSerializedName());
            if (faceTest != null) {
                json.addProperty("face_test", faceTest);
            }
            if (collision) {
                json.addProperty("shape", "collision");
            }
        });
    }

    private Cond solid(int[] offset) {
        BitSet bits = new BitSet();
        for (int id = 0; id < states.size(); id++) {
            bits.set(id, states.get(id).isSolid());
        }
        return new Leaf("solid", offset, bits, json -> {});
    }

    private Cond tag(int[] offset, String tag) {
        TagKey<Block> key = tagKey(BuiltInRegistries.BLOCK, tag);
        BitSet bits = new BitSet();
        for (int id = 0; id < states.size(); id++) {
            bits.set(id, states.get(id).is(key));
        }
        return new Leaf("matching_block_tag", offset, bits, json -> json.addProperty("tag", tag));
    }

    private Cond blocks(int[] offset, List<String> ids, Map<String, String> properties) {
        BitSet bits = new BitSet();
        for (int id = 0; id < states.size(); id++) {
            BlockState state = states.get(id);
            boolean member = ids.contains(BuiltInRegistries.BLOCK.getKey(state.getBlock()).toString());
            bits.set(id, member && properties.entrySet().stream().allMatch(entry -> hasValue(state, entry.getKey(), entry.getValue())));
        }
        return new Leaf("matching_blocks", offset, bits, json -> {
            json.add("blocks", ids.size() == 1 ? new JsonPrimitive(ids.get(0)) : stringArray(ids));
            addState(json, properties);
        });
    }

    private Cond fluid(int[] offset, String fluids, Map<String, String> properties) {
        TagKey<Fluid> key = fluids.startsWith("#") ? tagKey(BuiltInRegistries.FLUID, fluids.substring(1)) : null;
        BitSet bits = new BitSet();
        for (int id = 0; id < states.size(); id++) {
            FluidState fluid = states.get(id).getFluidState();
            boolean member = key != null
                ? fluid.is(key)
                : BuiltInRegistries.FLUID.getKey(fluid.getType()).toString().equals(fluids);
            boolean matches = properties.entrySet().stream().allMatch(entry -> switch (entry.getKey()) {
                case "level" -> String.valueOf(fluid.getAmount()).equals(entry.getValue());
                case "source" -> String.valueOf(fluid.isSource()).equals(entry.getValue());
                default -> false;
            });
            bits.set(id, member && matches);
        }
        return new Leaf("matching_fluids", offset, bits, json -> {
            json.addProperty("fluids", fluids);
            addState(json, properties);
        });
    }

    private static void addState(JsonObject json, Map<String, String> properties) {
        if (!properties.isEmpty()) {
            JsonObject state = new JsonObject();
            new java.util.TreeMap<>(properties).forEach(state::addProperty);
            json.add("state", state);
        }
    }

    private static JsonArray stringArray(List<String> values) {
        JsonArray array = new JsonArray();
        values.forEach(array::add);
        return array;
    }

    private static <T> TagKey<T> tagKey(Registry<T> registry, String id) {
        List<TagKey<T>> found = new ArrayList<>();
        registry.getTags().forEach(named -> {
            if (named.key().location().toString().equals(id)) {
                found.add(named.key());
            }
        });
        if (found.size() != 1) {
            throw new IllegalStateException("the registry has no tag " + id);
        }
        return found.get(0);
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    private static boolean hasValue(BlockState state, String name, String value) {
        Property property = state.getBlock().getStateDefinition().getProperty(name);
        return property != null && state.hasProperty(property)
            && Util.getPropertyName(property, state.getValue(property)).equals(value);
    }

    private interface Cond {
        boolean eval(int[] world);

        JsonObject json();

        void reads(Set<Integer> out);

        void leaves(List<Leaf> out);
    }

    private static final class Leaf implements Cond {
        final String type;
        final int[] offset;
        final BitSet bits;
        final Consumer<JsonObject> fields;

        Leaf(String type, int[] offset, BitSet bits, Consumer<JsonObject> fields) {
            this.type = type;
            this.offset = offset;
            this.bits = bits;
            this.fields = fields;
        }

        public boolean eval(int[] world) {
            return bits.get(world[cell(offset)]);
        }

        public JsonObject json() {
            JsonObject json = new JsonObject();
            json.addProperty("type", "minecraft:" + type);
            JsonArray array = new JsonArray();
            for (int axis : offset) {
                array.add(axis);
            }
            json.add("offset", array);
            fields.accept(json);
            return json;
        }

        public void reads(Set<Integer> out) {
            out.add(cell(offset));
        }

        public void leaves(List<Leaf> out) {
            out.add(this);
        }
    }

    private static final class Not implements Cond {
        final Cond inner;

        Not(Cond inner) {
            this.inner = inner;
        }

        public boolean eval(int[] world) {
            return !inner.eval(world);
        }

        public JsonObject json() {
            JsonObject json = new JsonObject();
            json.addProperty("type", "minecraft:not");
            json.add("predicate", inner.json());
            return json;
        }

        public void reads(Set<Integer> out) {
            inner.reads(out);
        }

        public void leaves(List<Leaf> out) {
            inner.leaves(out);
        }
    }

    private static final class Group implements Cond {
        final String type;
        final List<Cond> parts;

        Group(String type, List<Cond> parts) {
            this.type = type;
            this.parts = parts;
        }

        public boolean eval(int[] world) {
            for (Cond part : parts) {
                if (part.eval(world) == type.equals("any_of")) {
                    return type.equals("any_of");
                }
            }
            return !type.equals("any_of");
        }

        public JsonObject json() {
            JsonObject json = new JsonObject();
            json.addProperty("type", "minecraft:" + type);
            JsonArray predicates = new JsonArray();
            parts.forEach(part -> predicates.add(part.json()));
            json.add("predicates", predicates);
            return json;
        }

        public void reads(Set<Integer> out) {
            parts.forEach(part -> part.reads(out));
        }

        public void leaves(List<Leaf> out) {
            parts.forEach(part -> part.leaves(out));
        }
    }

    private final class Level implements InvocationHandler {
        private final LevelReader level = (LevelReader) Proxy.newProxyInstance(
            LevelReader.class.getClassLoader(), new Class<?>[] {LevelReader.class}, this
        );
        private final ScheduledTickAccess ticks = (ScheduledTickAccess) Proxy.newProxyInstance(
            ScheduledTickAccess.class.getClassLoader(), new Class<?>[] {ScheduledTickAccess.class}, this::tick
        );
        private final RandomSource random = RandomSource.create(0);
        private int[] world;
        private boolean scheduled;

        Boolean survives(BlockState subject, int[] world) {
            this.world = world;
            try {
                return subject.canSurvive(level, P);
            } catch (LevelRead read) {
                return null;
            }
        }

        Boolean removedBy(BlockState subject, int[] world, Direction from) {
            this.world = world;
            this.scheduled = false;
            try {
                BlockState result = subject.updateShape(
                    level, ticks, P, from, P.relative(from), states.get(world[cell(new int[] {from.getStepX(), from.getStepY(), from.getStepZ()})]), random
                );
                return scheduled || !result.is(subject.getBlock());
            } catch (LevelRead read) {
                return null;
            }
        }

        private Object tick(Object proxy, Method method, Object[] args) {
            if (method.getName().equals("scheduleTick") && args.length >= 2 && args[1] instanceof Block) {
                scheduled = true;
            }
            return null;
        }

        private BlockState stateAt(BlockPos pos, String method) {
            int[] offset = {pos.getX() - P.getX(), pos.getY() - P.getY(), pos.getZ() - P.getZ()};
            for (int axis : offset) {
                if (axis < -1 || axis > 1) {
                    throw new LevelRead(method + " beyond the cube");
                }
            }
            return states.get(world[cell(offset)]);
        }

        @Override
        public Object invoke(Object proxy, Method method, Object[] args) throws Throwable {
            if (method.getDeclaringClass() == Object.class) {
                return switch (method.getName()) {
                    case "hashCode" -> System.identityHashCode(proxy);
                    case "equals" -> proxy == args[0];
                    default -> "survival probe level";
                };
            }
            if (method.getName().equals("getBlockState") && args.length == 1 && args[0] instanceof BlockPos pos) {
                return stateAt(pos, "getBlockState");
            }
            if (method.getName().equals("getFluidState") && args.length == 1 && args[0] instanceof BlockPos pos) {
                return stateAt(pos, "getFluidState").getFluidState();
            }
            if (method.getName().equals("getBlockEntity") && args.length == 1 && args[0] instanceof BlockPos pos) {
                stateAt(pos, "getBlockEntity");
                return null;
            }
            if (method.isDefault()) {
                return InvocationHandler.invokeDefault(proxy, method, args);
            }
            throw new LevelRead(method.getName());
        }
    }

    private static final class LevelRead extends RuntimeException {
        LevelRead(String what) {
            super(what, null, false, false);
        }
    }
}
