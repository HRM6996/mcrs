use glam::Vec3;
use mcrs_minecraft_entity_animation::{AnimateTarget, ChannelKind, EntityAnimation, Pose, Rig};
use mcrs_molang_vm::ScalarVm;

use crate::pose_program::{ClipTime, InputLayout, SAMPLE_LIMIT};
use crate::records::{InputRecord, StateRecord};

#[derive(Clone, Copy, Debug)]
pub struct InputFrame<'a> {
    pub layout: &'a InputLayout,
    pub rig: &'a Rig,
    pub state: &'a StateRecord,
    pub clock: f32,
}

#[must_use]
pub fn input_record(
    frame: InputFrame<'_>,
    animation: &mut EntityAnimation,
    vm: &mut ScalarVm,
    pose: &mut Pose,
) -> InputRecord {
    let InputFrame {
        layout,
        rig,
        state,
        clock,
    } = frame;
    let mut record = InputRecord::default();
    let mut samples_state = false;
    for (index, (entry, inputs)) in rig.animate.iter().zip(&layout.entries).enumerate() {
        let clip = match entry.target {
            AnimateTarget::Clip(clip) => rig.clips.get(clip),
            _ => None,
        };
        let (Some(clip), Some(instance)) = (clip, animation.instance(index)) else {
            continue;
        };
        let plays = instance.weight.is_finite()
            && instance.weight != 0.0
            && instance.sample_time(clip).is_some();
        if !plays {
            continue;
        }
        if let Some(value) = inputs.weight.and_then(|at| record.values.get_mut(at)) {
            *value = instance.weight;
        }
        let time = match inputs.time {
            ClipTime::Start(at) => Some((at, clock - instance.time * 20.0)),
            ClipTime::Value(at) => Some((at, instance.time)),
            ClipTime::Clock | ClipTime::Expression | ClipTime::Unread => None,
        };
        if let Some((at, time)) = time
            && let Some(value) = record.values.get_mut(at)
        {
            *value = time;
        }
        samples_state |= layout.channels.iter().any(|channel| channel.entry == index);
    }
    for input in &layout.queries {
        if let Some(value) = record.values.get_mut(input.value) {
            *value = animation
                .query_number(input.slot)
                .filter(|number| number.is_finite())
                .unwrap_or(0.0);
        }
    }
    for input in &layout.variables {
        if let Some(value) = record.values.get_mut(input.value) {
            *value = animation
                .variables()
                .get(input.slot)
                .and_then(|raw| u32::try_from(raw).ok())
                .map(f32::from_bits)
                .filter(|number| number.is_finite())
                .unwrap_or(0.0);
        }
    }
    if samples_state {
        let rest = |bone: usize| {
            state
                .drawn_models()
                .filter_map(|model| layout.rest.iter().find(|rest| rest.model == model))
                .find_map(|rest| rest.rotations.get(bone).copied()?)
                .unwrap_or(Vec3::ZERO)
        };
        animation.sample_channels(rig, vm, rest, pose, |entry, bone, kind, sample| {
            let axes = layout.state_axes(entry, bone, kind);
            for (slot, raw) in axes.into_iter().zip(sample) {
                if let Some(value) = slot.and_then(|at| record.values.get_mut(at)) {
                    *value = state_value(kind, raw);
                }
            }
        });
    }
    record
}

fn state_value(kind: ChannelKind, raw: f32) -> f32 {
    if raw.is_finite() {
        raw.clamp(-SAMPLE_LIMIT, SAMPLE_LIMIT)
    } else if kind == ChannelKind::Scale {
        1.0
    } else {
        0.0
    }
}
