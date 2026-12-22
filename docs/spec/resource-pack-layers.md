# Layers of resource packs: behavioural specification

Version: see `assets/minecraft/version.json`.

This document states how the client combines the files of several resource packs that are active
at the same time. Most files replace each other as whole files. Some file kinds combine: the
client reads the file of each pack and joins the contents. The document does not prescribe an
architecture.

## 0. Conventions

### 0.1 Terms

- **Pack**: a resource pack. Its files are under `assets/<namespace>/`.
- **Pack order**: the order of the active packs, from the lowest to the highest. A pack is
  **above** another pack when it is higher in this order.
- **Base pack**: the pack with the files that the game ships: the client jar and the asset index
  of the game version. It is the lowest pack.
- **Path**: the namespace and the path of a file in a pack, for example
  `assets/minecraft/lang/en_us.json`.
- **Winning file**: for a path, the file of the highest pack that holds the path.
- **File stack**: for a path, the files of all packs that hold the path, from the lowest to the
  highest pack.
- **Content error**: an error in the text of a file, for example text that is not JSON or a field
  that is not valid.
- **Language table**: the map from a translation key to a template, as `text-component.md`,
  section 0, defines it. An **entry** is one key with its template.
- **Selected language**: the language that the player selects, by its code, for example `de_de`.
- **Texture metadata**: the file with the path of a texture and the extra extension `.mcmeta`.
- **Atlas definition**: a file `assets/<namespace>/atlases/<path>.json`. It has the list
  `sources`.
- **Source**: one object of `sources`. It adds sprites to the atlas or removes sprites from it.
- **Sprite name**: the identifier under which an atlas holds a sprite.

A pack filter hides files, as section 7 states. "Holds" does not include a hidden file.

### 0.2 Provenance and confidence

The labels of `registry.md`, section 0.3, apply. The kinds of rule are those of `README.md`,
section "Semantics, not accidents". The artefact of a rule with the label
`source_suggested_black_box_confirmed` is an experiment of section 9, which the rule names.

### 0.3 Comparison of names

Each comparison of a name in this document is exact, and case is not ignored. A name is a path, a
translation key, a language code, a font id, a sprite name or a sound event.

### 0.4 ID prefixes

| Prefix | Subject |
|--------|---------|
| `RPL-DEF` | the default rule and the list of the file kinds that combine |
| `RPL-LANG` | language files |
| `RPL-DEPR` | the deprecated translation keys |
| `RPL-FONT` | font definitions |
| `RPL-ATLAS` | atlas definitions |
| `RPL-META` | texture metadata |
| `RPL-FILT` | pack filters |
| `RPL-FMT` | the format fields of `pack.mcmeta` |
| `RPL-OTH` | the other file kinds that combine |
| `RPL-EXP` | experiments |
| `RPL-DEV` | intentional deviations |

### 0.5 Scope

In scope:

- The files that the client uses, and the order in which it joins them.
- The effect of a content error in the file of one pack.
- The check of the format fields of `pack.mcmeta`, and the overlay directories inside one pack.

Out of scope:

- The choice and the order of the active packs.
- The placeholders of a template, and a change of a template at the load.

---

## 1. The default rule

### RPL-DEF-001: One file for a path

- **Inputs:** a path, and the active packs.
- **Behavior:**
  1. The client uses the winning file. It does not read the file of a lower pack.
  2. The client does not join a part of the winning file with a part of a lower file.
  3. When the winning file has a content error, the client does not use the file of a lower pack.
     The result is the same as with only the winning file.
  4. The same file name in two namespaces is two paths. A file in one namespace never replaces a
     file in another namespace.
  5. This rule applies to each file kind that RPL-DEF-002 does not list.
- **Example:** a pack above the base pack holds `textures/gui/icon.png` with a text that is not an
  image. The client shows the missing texture, not the image of the base pack.

Provenance: `source_suggested_black_box_confirmed` (RPL-EXP-01 for items 1 and 2, RPL-EXP-05 for
item 3 with a texture); item 4 follows from the pack layout. Kind: semantic. Confidence: high.

### RPL-DEF-002: File kinds that combine

- **Behavior:** the client combines the files of several packs only for these kinds:

| Path | What combines | Rule |
|------|---------------|------|
| `lang/<code>.json` | the entries, also between namespaces | RPL-LANG-002 |
| `font/<path>.json` | the lists of providers | RPL-FONT-001 |
| `atlases/<path>.json` | the lists of sources | RPL-ATLAS-001 |
| `blockstates/<path>.json` | the states of the block | RPL-OTH-001 |
| `sounds.json` | the sound events | RPL-OTH-002 |
| `pack.mcmeta`, field `language` | the list of languages | RPL-OTH-003 |

- **Edge cases:** texture metadata does not combine, but its pack can differ from the pack of the
  texture (RPL-META-001).

Provenance: `source_suggested_black_box_confirmed` (RPL-EXP-02 to RPL-EXP-07 for the rows of the
table); `source_suggested` for the statement that no other kind combines. Kind: semantic.
Confidence: high.

---

## 2. Language files

### RPL-LANG-001: The files of a language

- **Inputs:** a language code `<code>`.
- **Behavior:** the client reads `assets/<namespace>/lang/<code>.json` in each namespace that at
  least one active pack holds. In each namespace, it reads the full file stack.
- **Postconditions:** a pack can add translations in its own namespace. The translation keys have
  no namespace, so the entries of all namespaces go into one language table.

Provenance: `source_suggested_black_box_confirmed` (RPL-EXP-02). Kind: semantic. Confidence: high.

### RPL-LANG-002: How the entries combine

- **Inputs:** the active packs, and the selected language.
- **Behavior:**
  1. The client adds the entries in this order:
     - first all files of `en_us`, then all files of the selected language (RPL-LANG-004);
     - in one language, one namespace after another namespace (RPL-LANG-003);
     - in one namespace, the file stack from the lowest to the highest pack.
  2. An entry replaces the entry with the same key that the client added before it.
  3. An entry that no later file replaces stays.
- **Postconditions:**
  - In one language and one namespace, the entry of the highest pack wins.
  - The selected language wins over `en_us`, also when the `en_us` entry is in a higher pack.
  - A key that the selected language does not have shows the `en_us` text.
- **Example:** the selected language is `de_de`.

| Pack | File | Entries |
|------|------|---------|
| base | `minecraft/lang/en_us.json` | `a` = `A0`, `b` = `B0` |
| base | `minecraft/lang/de_de.json` | `a` = `DE0` |
| above | `minecraft/lang/en_us.json` | `a` = `A1`, `c` = `C1` |

  The language table has `a` = `DE0`, `b` = `B0` and `c` = `C1`. With the selected language
  `en_us`, `a` is `A1`.

Provenance: `source_suggested_black_box_confirmed` (RPL-EXP-02). Kind: semantic. Confidence: high.

### RPL-LANG-003: One key in two namespaces

- **Inputs:** one language, and a key that files of two namespaces hold.
- **Behavior:**
  1. The client adds the entries of the namespace `minecraft` before the entries of each other
     namespace.
  2. The order of the other namespaces is unspecified. It must be the same for each load with the
     same set of namespaces.
- **Postconditions:** an entry in another namespace replaces the entry in `minecraft`. This is
  also true when the pack of the other namespace is below the pack of the `minecraft` entry. The
  pack order decides only inside one namespace.

Provenance: `source_suggested_black_box_confirmed` (RPL-EXP-02) for item 1; `design` for the bound
in item 2, because a player must not see a different text after a restart. Kind: semantic for item
1, unspecified for item 2. Confidence: high.

### RPL-LANG-004: The languages that the client reads

- **Inputs:** the selected language, and the list of languages (RPL-OTH-003).
- **Behavior:**
  1. The client always reads `en_us`.
  2. The client reads the selected language only when the list of languages holds its code. When
     the list does not hold the code, the language table has only the entries of `en_us`.
  3. A language that the client reads must have at least one file in some namespace. When it has
     no file, the client keeps the language table that it had before.
  4. In the case of item 3, the client shows a screen. Its title is
     `options.language.load_translations_failed`. Its message is
     `options.language.empty_or_missing_translation` with the language code as the argument.
- **Postconditions:** a language with a file in only one namespace, which can be a namespace other
  than `minecraft`, is a language with a file. The other keys show the `en_us` text.

Provenance: `source_suggested_black_box_confirmed` for items 1 to 3 and the postcondition
(RPL-EXP-02); `source_suggested` for the screen of item 4 (section 11). Kind: semantic.
Confidence: high for items 1 to 3, medium for item 4.

### RPL-LANG-005: The content of a language file

- **Behavior:**
  1. A language file is a JSON object. Each member is one entry.
  2. The value of a member is a string. A number or a boolean gives its JSON text as the template,
     for example `1.50` gives `1.50`.
  3. Each of these is a content error of the file:
     - the file is empty, or it is not JSON;
     - the root is not an object;
     - a value is an array, an object or `null`.
- **Edge cases:** the result for text that only a lenient JSON parser accepts, for example a
  comment, is unspecified.

Provenance: `source_suggested_black_box_confirmed` (RPL-EXP-03). Kind: semantic for items 1 to 3,
unspecified for the edge case. Confidence: high.

### RPL-LANG-006: A content error in the language file of one pack

- **Inputs:** a file stack in which one file has a content error (RPL-LANG-005).
- **Behavior:**
  1. The file with the content error gives no entry. This includes the valid members of the file.
  2. The client keeps the entries of each other file: of the lower packs, of the higher packs, of
     the other namespaces and of the other language.
  3. The client reports the error with the path of the file and the name of the pack.
- **Postconditions:** the player sees the translations of all packs, without those of the one
  file.
- **Example:** three packs hold `en_us` files, and the file of the middle pack is `[]`. The
  language table is the same as with only the lowest pack and the highest pack.

Provenance: `design` (RPL-DEV-001). Kind: deviation. Confidence: high.

### RPL-LANG-007: Keys that a pack cannot replace

- **Behavior:** the client ignores an entry when these two conditions are true:
  - the key starts with `menu.custom_options` or with `menu.custom_screen_info`;
  - the entry comes from a pack that the game does not ship.
- **Postconditions:** the texts that tell a player that a server made a screen (`dialog.md`) stay
  as the game ships them. The other entries of the file apply. An ignored entry is not a content
  error.

Provenance: `source_suggested_black_box_confirmed` (RPL-EXP-02). Kind: semantic. Confidence: high.

---

## 3. Deprecated translation keys

### RPL-DEPR-001: The file of the deprecated keys

- **Behavior:**
  1. The file is `assets/minecraft/lang/deprecated.json` of the client jar. It is a JSON object
     with two required fields:

| Field | JSON type | Meaning |
|-------|-----------|---------|
| `removed` | array of strings | the keys that the language table must not hold |
| `renamed` | object of strings | each member maps an old key to a new key |

  2. The client reads only this one file. It ignores a file `lang/deprecated.json` of each other
     pack, in each namespace. Thus this file neither combines nor follows RPL-DEF-001.
- **Edge cases:** `deprecated` is not a language code of the game.

Provenance: `source_suggested_black_box_confirmed` (the client jar for the layout,
RPL-EXP-04 for item 2). Kind: semantic. Confidence: high.

### RPL-DEPR-002: When and how the client applies the file

- **Inputs:** the language table after RPL-LANG-002, with the entries of all packs, all namespaces
  and both languages.
- **Behavior:**
  1. The client applies the file one time, to the complete language table.
  2. First, it removes each key of `removed`. The pack that gave the entry has no effect.
  3. Then, for each member of `renamed`, the new key gets the template of the old key. The old key
     has no entry after that.
  4. The template of the old key replaces an entry that the new key had. When the old key has no
     entry, the new key has no entry after that.
  5. A member that maps a key to the same key changes nothing.
- **Postconditions:**
  - A pack changes the text of a new key through the old key. An entry for only the new key has no
    effect, because the base pack holds each old key.
  - A pack cannot bring back a key of `removed`.
- **Example:** `renamed` maps `attribute.name.nameplate_distance` to
  `attribute.name.name_tag_distance`. A pack that sets the first key changes the text that the
  game shows for the second key. A pack that sets only the second key changes nothing.

Provenance: `source_suggested_black_box_confirmed` (RPL-EXP-04; the client jar holds each
old key in its `en_us` language file). Kind: semantic. Confidence: high.

---

## 4. Font definitions

### RPL-FONT-001: The files of one font

- **Inputs:** the file stack of `assets/<namespace>/font/<path>.json`.
- **Behavior:**
  1. The providers of all packs combine for one font id. FONT-DEF-001 of `client-font.md` states
     the files.
  2. For one code point, FONT-ORD-001 and FONT-ORD-002 state the choice: the packs from the
     highest to the lowest, and in one file the providers in file order. The first provider with a
     glyph gives the glyph.
  3. A `reference` stands for the combined font of its id (FONT-PROV-001), not for the file of one
     pack. Thus a file for `include/default` in a higher pack also changes `minecraft:default`.
  4. A definition with a content error gives no provider, also when its other providers are valid.
     A provider of an unknown type is a content error. A valid `ttf` provider is not
     (FONT-PROV-009). The definitions of the other packs stay (FONT-DEF-001, item 4).
  5. A definition of a pack above the base pack gives no provider when the client cannot read the
     data of one of its providers, for example an absent texture or an absent font file of a `ttf`
     provider. The definitions of the other packs stay (RPL-DEV-002). For the base pack,
     FONT-DEF-001, item 5, applies.
- **Example:** the numbers are the advances of `space` providers. The file of the base pack gives
  `A` = 10, `B` = 10 and `C` = 10. The file of a higher pack has two providers: `A` = 20, then `A`
  = 21 and `B` = 21. The font has `A` = 20, `B` = 21 and `C` = 10.

Provenance: `source_suggested_black_box_confirmed` (RPL-EXP-06) for items 1 to 4; `design` for
item 5. Kind: client agreement for items 1 to 4, deviation for item 5. Confidence: high.

---

## 5. Atlas definitions

### RPL-ATLAS-001: The files of one atlas

- **Inputs:** the file stack of `assets/<namespace>/atlases/<path>.json`.
- **Behavior:**
  1. The client joins the lists `sources` of all files into one list. The files go from the lowest
     to the highest pack. In one file, the sources stay in file order.
  2. The client applies the sources in the order of the joined list. A source adds its sprites. A
     sprite replaces the sprite with the same sprite name that an earlier source added.
  3. A source reads the winning file of a texture (RPL-DEF-001). The pack of the source has no
     effect on this. A source that lists a directory lists the files of all packs.
- **Postconditions:**
  - For one sprite name, the source of the highest pack wins. In one file, the last source wins.
  - A pack that only replaces a texture needs no atlas definition.
- **Edge cases:**
  - A source that names a texture that no pack holds adds no sprite. The sprite of an earlier
    source with the same sprite name stays.
  - A source that names a texture with a content error still replaces the earlier sprite. The
    sprite name then has no sprite.

Provenance: `source_suggested_black_box_confirmed` (RPL-EXP-05). Kind: semantic. Confidence: high.

### RPL-ATLAS-002: The filter source

- **Inputs:** a source
  `{"type": "minecraft:filter", "pattern": {"namespace": <regex>, "path": <regex>}}`. Both fields
  of `pattern` are optional.
- **Behavior:**
  1. The filter removes each sprite that an earlier source of the joined list added and that the
     pattern matches. Thus a filter of a higher pack removes sprites of the lower packs.
  2. The filter does not act on a later source. A later source can add the same sprite name again.
     The later source can be in the same file or in a higher pack.
  3. The pattern matches when `namespace` matches the namespace of the sprite name and `path`
     matches its path. A field that is absent matches each value.
  4. A regular expression matches when it matches a part of the text. Its syntax is that of
     REG-PACK-004 of `registry.md`.
  5. The pattern tests the sprite name, not the path of the texture. For example, it tests
     `item/apple`, not `textures/item/apple.png`.
- **Postconditions:** a sprite that the filter removes does not exist in the atlas. Its texture
  file stays available to each other use.

Provenance: `source_suggested_black_box_confirmed` (RPL-EXP-05); `source_suggested` for the syntax
of the regular expression. Kind: semantic. Confidence: high.

### RPL-ATLAS-003: A content error in the atlas definition of one pack

- **Behavior:**
  1. Each of these is a content error of the file:
     - text that is not strict JSON;
     - a root that has no list `sources`;
     - a source without `type`, or with a type that RPL-ATLAS-004 does not list;
     - a source without a required field, or with a field value that RPL-ATLAS-002 or RPL-ATLAS-004
       does not permit.
  2. A file with a content error gives no source. This includes the valid sources of the file.
  3. The sources of the other packs stay. The client reports the error with the id of the atlas
     and the name of the pack.
  4. An empty list `sources` is valid. A field that these rules do not name has no effect. An
     optional field with the value `null` is an absent field.

Provenance: `source_suggested_black_box_confirmed` (RPL-EXP-05). Kind: semantic. Confidence: high.

### RPL-ATLAS-004: The source types and their fields

- **Inputs:** one source of a list `sources`. The field `type` is an identifier. Without a
  namespace, it has the namespace `minecraft`. There are five types:

| Type | What it adds |
|------|--------------|
| `minecraft:single` | one texture |
| `minecraft:directory` | each texture of a directory |
| `minecraft:filter` | nothing; it removes sprites (RPL-ATLAS-002) |
| `minecraft:unstitch` | rectangles of one texture |
| `minecraft:paletted_permutations` | textures with other colours |

- **Fields:** "texture" is an identifier `<namespace>:<path>` that names the file
  `assets/<namespace>/textures/<path>.png`. "number" is a 64-bit floating point number.

| Type | Field | Value | Default |
|------|-------|-------|---------|
| `single` | `resource` | texture | required |
| `single` | `sprite` | identifier | the value of `resource` |
| `directory` | `source` | string | required |
| `directory` | `prefix` | string, can be empty | required |
| `filter` | `pattern` | object (RPL-ATLAS-002) | required |
| `unstitch` | `resource` | texture | required |
| `unstitch` | `divisor_x`, `divisor_y` | number | 1.0 |
| `unstitch` | `regions` | list of one or more regions | required |
| region | `sprite` | identifier | required |
| region | `x`, `y`, `width`, `height` | number | required |
| `paletted_permutations` | `textures` | list of textures, can be empty | required |
| `paletted_permutations` | `palette_key` | palette | required |
| `paletted_permutations` | `permutations` | object: a name to a palette, can be empty | required |
| `paletted_permutations` | `separator` | string | `_` |

  "palette" is an identifier `<namespace>:<path>` that names the file
  `assets/<namespace>/textures/palettes/<path>.png`.
- **Behavior of `single`:** the source adds the sprite name `sprite` with the texture `resource`.
- **Behavior of `directory`:** the source adds each file
  `assets/<namespace>/textures/<source>/<rest>.png` of each namespace. `<rest>` can hold a `/`.
  The sprite name is `<namespace>:<prefix><rest>`. The source adds no `/` after `prefix`.
- **Behavior of `unstitch`:** each region adds the sprite name `sprite`.
  1. `x` and `width` are multiplied by the width of the image and divided by `divisor_x`. `y` and
     `height` are multiplied by the height of the image and divided by `divisor_y`. Each result is
     rounded down to an integer.
  2. The four results are the rectangle of the image, in pixels, from the top left corner. Thus the
     default divisors give fractions of the image. The image width as `divisor_x` gives pixels.
  3. A rectangle that has no pixel, or that is not fully in the image, makes no image. The sprite
     name then shows the missing texture.
- **Behavior of `paletted_permutations`:** each pair of a texture and a member of `permutations`
  adds one sprite. The sprite name is the identifier of the texture, then `separator`, then the
  name of the member.
  1. The palette `palette_key` and the palette of the member must have the same number of pixels.
     The pixels go row by row, from the top left corner.
  2. The pixel `n` of the key maps to the pixel `n` of the palette of the member. A pixel of the
     key with alpha 0 maps nothing. When two pixels of the key have the same colour, the last one
     applies.
  3. A pixel of the texture takes the mapped colour when its red, green and blue are those of a
     pixel of the key. Its alpha has no effect on the choice.
  4. The alpha of the result is the alpha of the texture pixel multiplied by the alpha of the
     palette pixel, divided by 255 and rounded down to an integer.
  5. A pixel with alpha 0, and a pixel whose colour the key does not hold, do not change.
  6. When a palette is absent, is not an image, or has another number of pixels than the key, the
     sprite names of that member show the missing texture. The other members stay valid. When the
     palette `palette_key` is absent or is not an image, this applies to each member.
- **Edge cases:**
  - A texture that no pack holds adds no sprite, and the client writes a warning (RPL-ATLAS-001).
    An absent texture or palette is not a content error of the file.
  - A sprite name that shows the missing texture still replaces the sprite of an earlier source.
  - A sprite of `unstitch` and of `paletted_permutations` does not use the texture metadata.
  - Each of these is a content error of the file (RPL-DEV-004):
    - a `source` that is empty or that ends with `/`;
    - a `prefix`, a `separator` or a name in `permutations` with a character that the path of an
      identifier cannot have.
- **Example:** `{"type": "directory", "source": "block", "prefix": "block/"}` adds the file
  `textures/block/a/b.png` of the namespace `foo` as the sprite `foo:block/a/b`.

Provenance: `source_suggested_black_box_confirmed` (RPL-EXP-05); `source_suggested` for the
metadata; `design` for the content errors of the last edge case. Kind: semantic, and deviation for
those content errors. Confidence: high.

---

## 6. Texture metadata

### RPL-META-001: The pack of the metadata

- **Inputs:** a texture, and the packs that hold its texture metadata.
- **Behavior:**
  1. Let `P` be the pack of the winning file of the texture.
  2. The client uses the texture metadata of the highest pack that holds it, when that pack is `P`
     or a pack above `P`.
  3. When only packs below `P` hold texture metadata, the texture has no metadata.
  4. The client uses one texture metadata file. It does not join the sections of two files.

| Texture | Metadata | Result |
|---------|----------|--------|
| pack 2 | pack 1 | no metadata |
| pack 1 | pack 2 | the metadata of pack 2 |
| pack 1 | pack 1 | the metadata of pack 1 |
| pack 1 | pack 1 and pack 2 | the metadata of pack 2, whole |
| pack 1 and pack 2 | pack 1 | the texture of pack 2, no metadata |

  Pack 2 is above pack 1.
- **Postconditions:** a pack that replaces an animated texture with a plain image, and holds no
  metadata, gets a plain image. A pack can also change only the metadata of a lower texture.
- **Edge cases:** the rule is the same for a texture that a source names and for a texture that a
  source finds in a directory.

Provenance: `source_suggested_black_box_confirmed` (RPL-EXP-07). Kind: semantic. Confidence: high.

### RPL-META-002: Metadata with a content error

- **Behavior:** when the texture metadata that RPL-META-001 selects has a content error, the
  client does not use the metadata of a lower pack. The result is that of a texture whose metadata
  has a content error. For a GUI sprite, GSPR-META-002 of `client-gui-sprite.md` states it.

Provenance: `source_suggested_black_box_confirmed` (RPL-EXP-07, a sprite of an atlas). Kind:
semantic. Confidence: high.

---

## 7. The file `pack.mcmeta`

### RPL-FILT-001: The effect of a pack filter on this document

- **Inputs:** the section `filter` in the `pack.mcmeta` of a pack `F`, with the list `block`.
- **Behavior:**
  1. REG-PACK-004 of `registry.md` states the match of a file, also for a resource pack. The path
     that it tests is the path inside the namespace, for example `lang/en_us.json`.
  2. A file that the filter matches in a pack below `F` is hidden. Each rule of sections 1 to 6
     and 8 acts as if the lower pack does not hold that file.
  3. The filter does not hide a file of `F` or of a pack above `F`.
  4. The filter can hide the texture metadata and not the texture. The texture then has no
     metadata from the packs below `F`.
  5. The filter has no effect on the file of RPL-DEPR-001 and on `pack.mcmeta`.
- **Postconditions:** with a filter, a file kind that combines can act as a kind that replaces.
  For example, `F` blocks `^lang/` and holds `lang/en_us.json`. The language table then has no
  entry of a lower pack.
- **Edge cases:** when the filter hides each `en_us` file and no file remains, item 3 of
  RPL-LANG-004 applies.

Provenance: `source_suggested_black_box_confirmed` (RPL-EXP-01); `source_suggested` for item 5.
Kind: semantic. Confidence: high.

### RPL-FMT-001: The format fields of a resource pack

- **Inputs:** the sections `pack` and `overlays` in the `pack.mcmeta` of a resource pack.
- **Relevant state:** the current resource pack format. Its major is `resource_major` and its minor
  is `resource_minor` of `assets/minecraft/version.json`.
- **Behavior:** REG-PACK-005 of `registry.md` states the check of both sections, also for a
  resource pack. Only these values are different:
  1. The last legacy format is 64.
  2. The current format is the resource pack format, not the data pack format.
  3. The files of an overlay are under `<directory>/assets/`, not under `<directory>/data/`.
- **Postconditions:** a pack whose `pack` section breaks a format rule stays available, and its
  compatibility is unknown. The client reads the files and the overlays of that pack as those of a
  compatible pack.
- **Edge cases:** a pack with only `"pack_format": 70` breaks the rules as a resource pack. As a
  data pack, it obeys the rules and is too old.

Provenance: `source_suggested_black_box_confirmed` (RPL-EXP-08). Kind: semantic. Confidence: high.

---

## 8. Other file kinds that combine

### RPL-OTH-001: Blockstate files

- **Behavior:** each file of the file stack gives parts to the states that it matches
  (`block-model-resolution.md`).
  1. A state uses only the highest file that matches it. A state that a higher file does not match
     uses a lower file.
  2. A file without `multipart` matches the states that a key of its `variants` matches.
  3. A file with `multipart` matches each state of the block. This includes a state for which no
     element of `multipart` applies. That state draws nothing (BMR-BS-006), and the parts of the
     lower files do not apply.
  4. A file with a content error of the whole file (BMR-BS-001) matches no state, and the other
     files stay. An unknown property or an unknown value in a condition of `multipart` is such an
     error (BMR-BS-004, RPL-DEV-003).
- **Example:** the lower file gives a part to each state of a fence. The higher file has only
  `{"multipart": [{"when": {"north": "true"}, "apply": {"model": "m"}}]}`. A state with
  `north=true` draws `m`. A state with `north=false` draws nothing.

Provenance: `source_suggested_black_box_confirmed` (RPL-EXP-07); `design` for the unknown property
and the unknown value of item 4. Kind: semantic, and deviation for that part. Confidence: high.

### RPL-OTH-002: Sound events

- **Behavior:** `assets/<namespace>/sounds.json` maps a sound event to its sounds.
  1. For each event, the sounds of a higher pack go after the sounds of the lower packs in one
     list.
  2. When the event of a higher pack has `"replace": true`, it discards the sounds and the
     subtitle of the lower packs.
  3. Without `replace`, the subtitle is that of the lowest pack that holds the event.
  4. A file with a content error gives no event, and the files of the other packs stay.

Provenance: `source_suggested_black_box_confirmed` (RPL-EXP-07). Kind: semantic. Confidence: high.

### RPL-OTH-003: The list of languages

- **Behavior:** the field `language` of `pack.mcmeta` maps a language code to its name, its region
  and its text direction. The list of languages has the codes of all packs. For a code that two
  packs hold, the lowest pack wins. When the field of one pack has a content error, that pack adds
  no language, and the languages of the other packs stay.

Provenance: `source_suggested_black_box_confirmed` (RPL-EXP-02). Kind: semantic. Confidence: high.

---

## 9. Experiments

Each experiment calls the game with the class path of `tools/vanilla-oracle`. No server and no
client window run. Each pack is a directory with only the files that the step names. Pack `L` is
the lowest pack, and it counts as a pack that the game ships. Pack `H` is above `L`.

### RPL-EXP-01: Default rule and filter

1. Put the same text file in `L` and in `H`, with different texts. Read the path. The result is
   the text of `H`.
2. Give a pack `F` above `L` the filter entries (`a`, `x`) and (`b`, `y`) for (`namespace`,
   `path`). Read `x.txt` and `y.txt` of the namespaces `a` and `b`. The files of `L` are hidden,
   also `a:y.txt` and `b:x.txt`. The file `b:y.txt` of `F` stays.
3. Add a pack with `a:x.txt` above `F`. The file of that pack is the result.
4. Give `F` the pattern `[`, which is not valid. No file is hidden.
5. Give `F` the filter `^lang/` and its own `en_us` file. The language table has only the entries
   of `F`. Repeat with `^atlases/` and an atlas definition. The atlas has only the sprites of `F`.

### RPL-EXP-02: Language files

1. Load the packs of the example of RPL-LANG-002, with `en_us` and then with `de_de`. The results
   are those of the example.
2. Put a pack between `L` and `H`. It has only the entry `a` in `assets/foo/lang/en_us.json`. The
   entry wins, although `H` has `a` in `minecraft`. Repeat with eight other namespaces, `realms`
   and `aaa` included. The result is the same.
3. Put twenty namespaces in one pack. The entries of `minecraft` are the first ones.
4. Give `H` the keys `menu.custom_options.title` and `menu.custom_options_x`. The first key keeps
   the text of `L`. The second key has no entry.
5. Give a language a file only in the namespace `foo`. The language loads, and the keys that it
   does not hold have the `en_us` text.
6. Give two packs the language `xx_xx` in `pack.mcmeta` with different names, and a third pack a
   field that is not valid. The list has the name of the lower pack. The codes of both packs are
   in the list.
7. Select a language that no `pack.mcmeta` lists, while its file exists. The language table has
   only the `en_us` entries.
8. Load a language table. Then select a language that `H` lists in `pack.mcmeta` and that has no
   file. The language table does not change.

### RPL-EXP-03: Content errors of a language file

1. Give `H` each of these `en_us` files in turn: an empty file, `nonsense`, `{"a":`, `[]`, and an
   object with a value that is an array, an object or `null`. Each file is a content error
   (RPL-DEV-001).
2. Give `H` the file `{"a": 1.50, "b": 1e3, "c": true}`. The templates are `1.50`, `1e3` and
   `true`.

### RPL-EXP-04: Deprecated keys

1. Give `L` the keys `block.minecraft.grass`, `attribute.name.nameplate_distance` and
   `attribute.name.name_tag_distance`. The first two keys have no entry. The third key has the
   template of the second key.
2. Give `H` a different template for the third key only. The result does not change.
3. Give `H` a different template for the second key only. The third key has that template.
4. Load only a pack that holds the third key and not the second key. The third key has no entry.
5. Give `H` the files `lang/deprecated.json` in `minecraft` and in `foo`, with keys that `L`
   holds. The result does not change.

### RPL-EXP-05: Atlas definitions

1. Give `L` and `H` a source for the same sprite name with textures of different colours. The
   sprite has the texture of `H`. Reverse the packs. The sprite has the texture of `L`.
2. Give `H` a source for the directory `dir`. The atlas has the textures of `dir` from both packs.
3. Give `H` these sources in order: a source for `keepf`, the filter `{"path": "eep"}`, a source
   for `keep`. `L` holds `keep`, `keep2` and `s`. The atlas has `keep` and `s`.
4. Put the same file below `L`. The atlas has `keep`, `keep2` and `s`.
5. Give `H` a filter for another namespace, and then the filter `{"path": "textures/lo"}`. No
   sprite goes away.
6. Put a pack between `L` and `H`. Give it each of these definitions in turn. The atlas is the same
   as without that pack.
   - an empty file;
   - `[]`;
   - a file with a comma after the last source;
   - a file with one valid source and one source of an unknown type.
7. Give `H` a source with a texture that does not exist. The sprite of `L` stays. Repeat with a
   texture file that is not an image. The sprite name has no sprite.
8. Give `H` only the texture that a source of `L` names. The sprite has the texture of `H`. Repeat
   with a file that is not an image. The sprite name has no sprite.
9. Give `H` one source of each type of RPL-ATLAS-004, first with only the required fields and then
   with all fields. Add a field that no rule names. Each source adds its sprites.
10. Remove each required field in turn, and give each field a value of another JSON type. The atlas
    has only the sprites of `L`. Repeat with an empty list `regions` and with a source without
    `type`.
11. Give `H` a source `unstitch` for an image of 4 × 2 pixels, with `divisor_x` 4 and `divisor_y`
    2. The region `x` 1.9, `y` 1, `width` 1, `height` 1 gives the second pixel of the second row.
    Repeat with the default divisors and `width` 2. The sprite name of the region has no sprite of
    its own.
12. Give `H` a source `paletted_permutations` for a texture with a pixel of alpha 128 and a colour
    of the key, whose palette pixel has alpha 128. The alpha of the result is 64. Repeat with a
    texture colour that the key does not hold. The pixel does not change.
13. Give one palette of step 12 another number of pixels. Repeat with a palette that does not exist.
    Only the sprite of that palette is absent.
14. Give `H` a `directory` with the `source` `d/`, and then with the `prefix` `A`. Repeat with the
    `separator` `A` (RPL-DEV-004).

### RPL-EXP-06: Font definitions

1. Load the packs of the example of RPL-FONT-001. The advances are those of the example.
2. Add a `reference` to the font `inc` as the first provider of the file of `L`. Add a pack above
   `H` with a file for `inc` that gives `C` = 30. The font of `L` then has `C` = 30, and `A` stays
   20.
3. Put a pack between `L` and `H`, with each of these files in turn: an empty file, `{`, `[]`, and
   a file with one valid provider and one provider of an unknown type. The result is that of step
   1.
4. Give `H` a `reference` to a font that does not exist. The font does not load, so the providers
   of `L` give no glyph (FONT-DEF-001, item 5). Repeat with a `bitmap` provider with a texture
   that does not exist. The result is the same.
5. Replace the provider of an unknown type in step 3 with a `ttf` provider that has only `file`. The
   file gives both providers. Repeat with each optional field of FONT-PROV-009.
6. Give the `ttf` provider of step 5 no `file`, a `shift` of one number, a `shift` with the number
   513, a `size` that is a string, and a `skip` that is a number, in turn. The file gives no provider.
7. Load a `ttf` provider of a TrueType font at the default values. Repeat with `size` 8 and
   `oversample` 4, and then with `shift` `[1, 2]`. The advance of each glyph is a multiple of 0.25.
   The shift moves the box right by 1 and down by 2, and it does not change the advance.
8. Load a `ttf` provider for a file that does not exist, for a text file, and for an OpenType font
   with CFF outlines. The load fails each time.

### RPL-EXP-07: Texture metadata, blockstates and sounds

1. Load each row of the table of RPL-META-001 with a `texture` section. The results are those of
   the table.
2. Give a pack metadata with a `texture` section, and a pack above it metadata with an `animation`
   section. The texture has no `texture` section.
3. Put metadata that is not JSON above the pack of a sprite with valid metadata. The sprite does
   not load.
4. Give `L` parts for each `axis` of `oak_log`, and `H` a part for only `axis=x`. The state
   `axis=x` has the part of `H`, and the other states have the parts of `L`.
5. Give `H` the blockstate file `[]`. Each state has the part of `L`. Repeat with an empty
   `multipart`.
6. Give `L` and `H` the sound event `e` with one sound and one subtitle each. The event has the
   sound of `L`, then the sound of `H`, and the subtitle of `L`.
7. Add `"replace": true` to the event of `H`. The event has only the sound and the subtitle of
   `H`.
8. Give `L` a part for each state of `oak_fence`. Give `H` a `multipart` with one element for
   `north=true`. The states with `north=true` have the part of `H`, and the other states have no
   part. Repeat with a condition that no state matches. No state has a part.
9. Give `H` in step 8 only the variant `north=true`. The other states have the part of `L`. Add a
   `multipart` with one element for `west=true`. The states with `north=false` and `west=false` have
   no part.
10. Give the `multipart` of `H` an unknown property, and then an unknown value (RPL-DEV-003).

### RPL-EXP-08: Format fields

`R` is `resource_major`. Each pack has a `description`, and the same text file with a different text
in `assets/` and in `o/assets/`. Read the compatibility of the pack and the text of the file.

1. Give the pack `"pack_format": 64`. The pack is too old. Repeat with 65, 70 and `R`. The pack is
   available, its compatibility is unknown, and the client reads its file.
2. Give the pack `"pack_format": 15` and `"supported_formats": [15, 64]`. The pack is too old.
   Repeat with `[15, 65]`. The compatibility is unknown.
3. Give the pack `min_format` 65 and `max_format` `R`. The pack is compatible. Add
   `"supported_formats": [65, R]`. The compatibility is unknown.
4. Give the pack `min_format` 64 and `max_format` `R`. The compatibility is unknown. Add
   `"supported_formats": [64, 64]` and `"pack_format": 64`. The pack is compatible.
5. Give the pack only `min_format`, then a `min_format` above `max_format`, then no format field.
   The pack is available each time, and its compatibility is unknown.
6. Remove `description`. The pack is not available. Repeat without the section `pack`, and with a
   file that is not JSON.
7. Give a compatible pack an overlay `o` for the format `R`. The text is that of the overlay. Give
   the section `pack` only `min_format`. The text does not change.
8. Give the overlay only `"formats": [15, 64]`. The text is that of `assets/`. Repeat with
   `[15, 65]`. The pack is not available.
9. Put an entry with only `directory` before the overlay of step 7. The text is that of the overlay.
   Give that entry a `directory` that is not a valid name. The pack is not available.
10. Put a second overlay `q` for the format `R` after the overlay of step 7. The text is that of `q`.
11. Give the pack `min_format` 60, `max_format` `R` and `"pack_format": 60`. Add `supported_formats`
    `[60, 64]` and then `[60, R]`. The pack is compatible. Repeat with `[60, 63]`, `[60, 66]` and
    `[61, 64]`. The compatibility is unknown.
12. Use `[60, 64]` in step 11, with `pack_format` `R`. The pack is compatible. Repeat with
    `pack_format` 20, and without it. The compatibility is unknown.
13. Give the pack `min_format` 14, `max_format` `R`, `"supported_formats": [14, 64]` and
    `"pack_format": 15`. The pack is compatible. Change `pack_format` to 14. The compatibility is
    unknown. Give the pack only `"pack_format": 14`. The pack is too old.
14. Give the pack only `"supported_formats": [14, 20]` and `"pack_format": 15`. The pack is too old.
    Repeat with `pack_format` 14 and 21. The compatibility is unknown.
15. Give a compatible pack an overlay `q` with `"formats": [15, 64]` and an overlay `o` with
    `min_format` 65 and `max_format` `R`. The pack is not available in each order of the entries.
16. Add `"formats": [65, R]` to `o` in step 15. The text is that of `o`. Repeat with `[66, R]` and
    `[65, 66]`. The pack is not available.
17. Remove `q` in step 16, or replace it with an entry that has only `directory`. The pack is not
    available, because `formats` is present and no range is legacy.
18. Give the pack of step 7 a second overlay with `min_format` 66 and `max_format` 65. The pack is
    not available. Repeat with an overlay that has only `min_format`. The result is the same.
19. Give a compatible pack `"pack_format": null` and `"supported_formats": null`. The pack is
    compatible. Give the overlay of step 7 `"formats": null`. The text is that of the overlay. Give
    `max_format` of the pack `null`. The compatibility is unknown. Give `max_format` of the overlay
    `null`. The pack is not available.
20. Give the overlay of step 7 the `directory` `""`, and then `null`. The pack is not available.
    Repeat with the `directory` `.`. The text is that of `assets/`.
21. Give the overlay of step 7 the `directory` `..`. Put the text file also in the directory that
    holds the pack. Read the text for a directory pack and for a `.zip` pack (REG-DEV-001 of
    `registry.md`).
22. Give a compatible pack `"features": null`, and then `{}` and `{"enabled": null}`. The pack is not
    available. Give it `"filter": null`, and then `{}`, `{"block": null}` and `{"block": [null]}`.
    The pack is compatible, and it hides no file of a lower pack. Give it the filter
    `{"block": [{"path": null}]}`. It hides each file of the lower pack.
23. Repeat steps 1 to 22 for a data pack. Use 81 for 64, `data_major` for `R` and `data/` for
    `assets/`. Move the numbers from 60 to 66 by the same difference. Each result is the same, except
    for 70 in step 1. That data pack is too old.

---

## 10. Intentional deviations

### RPL-DEV-001: A content error in the language file of one pack

- **Rule:** RPL-LANG-006.
- **Reference:** one language file with a content error stops the load of the whole language
  table. No pack gives an entry, and the client keeps the table that it had before. At the start
  of the client, that table is the `en_us` file of the client jar. The selected language, the
  translations of each other pack and the texts of the other namespaces are then absent. In a
  reload, the texts before the reload stay. RPL-EXP-03 shows this for each content error of
  RPL-LANG-005.
- **Reason:** a defect in one pack must not remove the texts of another pack. A definition with a
  content error of a font, an atlas, a blockstate or `sounds.json` also affects only its own file.
- **Visible to the client:** yes. With the reference, the player sees English texts and raw
  translation keys. With mcrs, the player sees all texts, without those of the one file.
- **Bug reference:** none.
- **Test:** a differential test does not compare a language file with a content error.

### RPL-DEV-002: A font definition whose data the client cannot read

- **Rule:** RPL-FONT-001, item 5.
- **Reference:** the font does not load for all packs. When the font is `minecraft:default`, the
  reference deactivates each pack above the base pack, loads again, and shows a message.
- **Reason:** a defect in one file of a pack must not remove the glyphs of the other packs or
  deactivate the packs.
- **Visible to the client:** yes. With mcrs, the player keeps the glyphs of the other packs.
- **Bug reference:** none.
- **Test:** a differential test does not compare a font with such a definition.

### RPL-DEV-003: An unknown property in the `multipart` of one pack

- **Rule:** RPL-OTH-001, item 4.
- **Reference:** an unknown property or an unknown value in a condition of `multipart` removes the
  blockstate files of all packs for the block. Each state of the block draws the missing model. The
  position of the pack in the stack has no effect. RPL-EXP-07, step 10, shows this.
- **Reason:** a defect in one pack must not remove the states of another pack. Each other content
  error of a blockstate file affects only its own file.
- **Visible to the client:** yes. With mcrs, the player sees the block of the other packs.
- **Bug reference:** none.
- **Test:** a differential test does not compare a block with such a file in a stack of two or more
  files.

### RPL-DEV-004: A source that makes a sprite name that is not valid

- **Rule:** RPL-ATLAS-004, the content errors of the last edge case.
- **Reference:** the file is valid. The load of the whole atlas fails when the client applies the
  source, so no pack gives a sprite. A `prefix`, a `separator` or a name in `permutations` has this
  effect only when a texture exists for the source. RPL-EXP-05, step 14, shows this.
- **Reason:** a defect in one pack must not remove the sprites of another pack. A check at the read
  of the file gives one result, with and without a texture.
- **Visible to the client:** yes. With mcrs, the player sees the sprites of the other packs.
- **Bug reference:** none.
- **Test:** a differential test does not compare an atlas with such a source.

---

## 11. Unresolved

1. RPL-LANG-004, item 4: no experiment shows the screen. To close this point:
   1. Give a pack a language in `pack.mcmeta`, and no language file for it.
   2. Start the vanilla client with the pack, and select the language.
   3. Read the screen.
