use mcrs_minecraft_mob_effect::{EffectChange, EffectSnapshot};

use crate::common::{KIND, Level, chain, effects_of, infinite, level};

struct Row {
    name: &'static str,
    before: &'static [Level],
    ticks: usize,
    after: &'static [Level],
    changes: &'static [Change],
}

#[derive(Clone, Copy, Debug)]
enum Change {
    Updated(Level),
    Refreshed(Level),
    Removed,
}

const ROWS: &[Row] = &[
    Row {
        name: "a duration of 0 ends at the next tick",
        before: &[level(0, 0)],
        ticks: 1,
        after: &[],
        changes: &[Change::Removed],
    },
    Row {
        name: "a duration of 3 stays for two ticks",
        before: &[level(0, 3)],
        ticks: 2,
        after: &[level(0, 1)],
        changes: &[],
    },
    Row {
        name: "a duration of 3 ends in the tick where 1 remains",
        before: &[level(0, 3)],
        ticks: 3,
        after: &[],
        changes: &[Change::Removed],
    },
    Row {
        name: "a duration that reaches a multiple of 600 is sent again",
        before: &[level(0, 601)],
        ticks: 1,
        after: &[level(0, 600)],
        changes: &[Change::Refreshed(level(0, 600))],
    },
    Row {
        name: "an infinite effect never ends",
        before: &[infinite(0)],
        ticks: 1200,
        after: &[infinite(0)],
        changes: &[],
    },
    Row {
        name: "the hidden effect ticks down with the active effect",
        before: &[level(0, 5), level(1, 2)],
        ticks: 1,
        after: &[level(1, 1), level(0, 4)],
        changes: &[],
    },
    Row {
        name: "the hidden effect takes over when the active effect reaches 0",
        before: &[level(0, 5), level(1, 2)],
        ticks: 2,
        after: &[level(0, 3)],
        changes: &[Change::Updated(level(0, 3))],
    },
    Row {
        name: "a promoted effect ends after the rest of its own duration",
        before: &[level(0, 5), level(1, 2)],
        ticks: 5,
        after: &[],
        changes: &[Change::Updated(level(0, 3)), Change::Removed],
    },
    Row {
        name: "a promotion to a multiple of 600 sends the update and the refresh",
        before: &[level(0, 602), level(1, 2)],
        ticks: 2,
        after: &[level(0, 600)],
        changes: &[
            Change::Updated(level(0, 600)),
            Change::Refreshed(level(0, 600)),
        ],
    },
    Row {
        name: "an infinite hidden effect takes over and never ends",
        before: &[infinite(0), level(1, 1)],
        ticks: 3,
        after: &[infinite(0)],
        changes: &[Change::Updated(infinite(0))],
    },
];

fn snapshot(level: Level) -> EffectSnapshot {
    EffectSnapshot {
        kind: KIND,
        amplifier: level.amplifier,
        duration: level.duration,
        flags: level.flags,
    }
}

#[test]
fn the_effect_tick_counts_down_promotes_the_hidden_effect_and_ends_the_effect() {
    for row in ROWS {
        let mut effects = effects_of(row.before);
        let mut changes = Vec::new();
        for _ in 0..row.ticks {
            effects.tick(&mut changes);
        }

        assert_eq!(chain(&effects), row.after, "{}", row.name);
        let expected: Vec<EffectChange> = row
            .changes
            .iter()
            .map(|change| match *change {
                Change::Updated(level) => EffectChange::Updated(snapshot(level)),
                Change::Refreshed(level) => EffectChange::Refreshed(snapshot(level)),
                Change::Removed => EffectChange::Removed(KIND),
            })
            .collect();
        assert_eq!(changes, expected, "{}", row.name);
    }
}
