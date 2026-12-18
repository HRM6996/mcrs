use std::hash::DefaultHasher;
use std::hash::Hasher;

use bevy_tasks::ComputeTaskPool;
use bevy_tasks::TaskPoolBuilder;
use mcrs_minecraft_damage::Vitals;
use mcrs_minecraft_engine_entity_motion_state::MotionState;
use mcrs_minecraft_engine_physics_fixtures::TestScene;
use mcrs_minecraft_entity_tick::EntityState;

const TICKS: u32 = 200;
const SEED: u64 = 11;
const SPREAD_HALF: i32 = 2;
const SPREAD_MOBS: u32 = 2_000;
const PENS_MOBS: u32 = 600;
const SPREAD_GOLDEN: u64 = 16_473_769_572_368_463_139;
const PENS_GOLDEN: u64 = 11_866_303_468_672_123_396;

fn use_threads(threads: usize) {
    ComputeTaskPool::get_or_init(|| TaskPoolBuilder::new().num_threads(threads).build());
    assert_eq!(
        ComputeTaskPool::get().thread_num(),
        threads,
        "each test runs in its own process, so it sets the size of the pool"
    );
}

fn run(mut scene: TestScene, ticks: u32) -> TestScene {
    for _ in 0..ticks {
        scene.steer();
        scene.step();
    }
    scene
}

fn assert_golden(scene: TestScene, golden: u64) {
    assert_eq!(
        state_hash(run(scene, TICKS)),
        golden,
        "the state after {TICKS} ticks is the same on every count of threads"
    );
}

fn state_hash(mut scene: TestScene) -> u64 {
    let world = scene.app.world_mut();
    let mut query = world.query::<(&MotionState, Option<&Vitals>)>();
    let mut states: Vec<(EntityState, Option<Vitals>)> = query
        .iter(world)
        .map(|(state, vitals)| (state.0, vitals.copied()))
        .collect();
    states.sort_by_key(|(state, _)| state.key);
    let mut hasher = DefaultHasher::new();
    hasher.write(format!("{states:?}").as_bytes());
    hasher.finish()
}

#[test]
fn the_spread_scene_ends_on_the_golden_state_at_1_thread() {
    use_threads(1);
    assert_golden(
        TestScene::spread(SPREAD_HALF, SPREAD_MOBS, SEED),
        SPREAD_GOLDEN,
    );
}

#[test]
fn the_spread_scene_ends_on_the_golden_state_at_8_threads() {
    use_threads(8);
    assert_golden(
        TestScene::spread(SPREAD_HALF, SPREAD_MOBS, SEED),
        SPREAD_GOLDEN,
    );
}

#[test]
fn the_pens_scene_ends_on_the_golden_state_at_1_thread() {
    use_threads(1);
    assert_golden(TestScene::pens(PENS_MOBS, SEED), PENS_GOLDEN);
}

#[test]
fn the_pens_scene_ends_on_the_golden_state_at_8_threads() {
    use_threads(8);
    assert_golden(TestScene::pens(PENS_MOBS, SEED), PENS_GOLDEN);
}

mod exhaustive {
    use super::*;

    const HALF: i32 = 16;
    const MOBS: u32 = 100_000;
    const SPREAD_GOLDEN: u64 = 6_234_518_884_549_682_065;
    const PENS_GOLDEN: u64 = 7_110_901_799_370_553_351;

    #[test]
    fn the_full_spread_scene_ends_on_the_golden_state_at_1_thread() {
        use_threads(1);
        assert_golden(TestScene::spread(HALF, MOBS, SEED), SPREAD_GOLDEN);
    }

    #[test]
    fn the_full_spread_scene_ends_on_the_golden_state_at_8_threads() {
        use_threads(8);
        assert_golden(TestScene::spread(HALF, MOBS, SEED), SPREAD_GOLDEN);
    }

    #[test]
    fn the_full_pens_scene_ends_on_the_golden_state_at_1_thread() {
        use_threads(1);
        assert_golden(TestScene::pens(MOBS, SEED), PENS_GOLDEN);
    }

    #[test]
    fn the_full_pens_scene_ends_on_the_golden_state_at_8_threads() {
        use_threads(8);
        assert_golden(TestScene::pens(MOBS, SEED), PENS_GOLDEN);
    }
}
