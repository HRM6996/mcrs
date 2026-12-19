use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::Has;
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{Query, Res, ResMut};
use mcrs_minecraft_engine_entity_motion_state::MotionHold;

use crate::health::{Dying, HurtTimers};

#[derive(Resource, Debug, Default)]
pub(crate) struct TimerWork {
    others: WorkList,
    players: WorkList,
    merged: Vec<Entity>,
}

#[derive(Debug, Default)]
struct WorkList {
    entities: Vec<Entity>,
    sorted: usize,
}

impl TimerWork {
    pub(crate) fn add(&mut self, entity: Entity, player: bool) {
        if player {
            self.players.entities.push(entity);
        } else {
            self.others.entities.push(entity);
        }
    }
}

impl WorkList {
    fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }

    fn deduplicate(&mut self, merged: &mut Vec<Entity>) {
        let Some((carried, added)) = self.entities.split_at_mut_checked(self.sorted) else {
            return;
        };
        if added.is_empty() {
            return;
        }
        added.sort_unstable();
        merged.clear();
        let mut carried = carried.iter().copied().peekable();
        let mut added = added.iter().copied().peekable();
        loop {
            let next = match (carried.peek(), added.peek()) {
                (Some(&left), Some(&right)) if right < left => added.next(),
                (Some(_), _) => carried.next(),
                (None, _) => added.next(),
            };
            let Some(next) = next else {
                break;
            };
            if merged.last() != Some(&next) {
                merged.push(next);
            }
        }
        core::mem::swap(&mut self.entities, merged);
        self.sorted = self.entities.len();
    }

    fn retain(&mut self, keep: impl FnMut(&Entity) -> bool) {
        self.entities.retain(keep);
        self.sorted = self.entities.len();
    }
}

pub(crate) fn has_other_timers(work: Res<TimerWork>) -> bool {
    !work.others.is_empty()
}

pub(crate) fn has_player_timers(work: Res<TimerWork>) -> bool {
    !work.players.is_empty()
}

pub(crate) fn count_timers(
    mut work: ResMut<TimerWork>,
    mut counted: Query<(&mut HurtTimers, Option<&mut Dying>, Has<MotionHold>)>,
) {
    let TimerWork { others, merged, .. } = &mut *work;
    others.deduplicate(merged);
    others.retain(|&entity| {
        let Ok((mut timers, dying, held)) = counted.get_mut(entity) else {
            return false;
        };
        if held {
            return true;
        }
        let mut next = *timers.state();
        next.decrease_hurt_time();
        next.decrease_damage_cooldown();
        timers.set_if_neq(HurtTimers::new(next));
        advance(dying) || next.is_counting()
    });
}

pub(crate) fn tick_player_cooldown(
    mut work: ResMut<TimerWork>,
    mut players: Query<&mut HurtTimers>,
) {
    let TimerWork {
        players: list,
        merged,
        ..
    } = &mut *work;
    list.deduplicate(merged);
    let mut iter = players.iter_many_mut(&list.entities);
    while let Some(next) = iter.fetch_next() {
        let Ok(mut timers) = next else {
            continue;
        };
        let mut next = *timers.state();
        next.decrease_damage_cooldown();
        timers.set_if_neq(HurtTimers::new(next));
    }
}

pub(crate) fn count_player_timers(
    mut work: ResMut<TimerWork>,
    mut players: Query<(&mut HurtTimers, Option<&mut Dying>)>,
) {
    work.players.retain(|&entity| {
        let Ok((mut timers, dying)) = players.get_mut(entity) else {
            return false;
        };
        let mut next = *timers.state();
        next.decrease_hurt_time();
        timers.set_if_neq(HurtTimers::new(next));
        advance(dying) || next.is_counting()
    });
}

fn advance(dying: Option<bevy_ecs::change_detection::Mut<Dying>>) -> bool {
    let Some(mut dying) = dying else {
        return false;
    };
    let mut next = *dying.state();
    next.advance();
    let next = dying.with_state(next);
    dying.set_if_neq(next);
    true
}
