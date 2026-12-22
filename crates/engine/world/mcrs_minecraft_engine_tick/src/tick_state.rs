use bevy_ecs::resource::Resource;
use bevy_ecs::system::Res;
use mcrs_minecraft_server_ticking::ServerTicking;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PaceEdit {
    StartSprint { ticks: u64 },
    StopSprint,
    TickRate { rate: f32 },
    Freeze,
    Unfreeze,
    Step { ticks: u64 },
    StopStep,
}

#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct TickState {
    pub(crate) ticking: ServerTicking,
    pub(crate) sprint: Option<SprintEnd>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SprintEnd {
    pub(crate) frozen: bool,
}

impl TickState {
    pub(crate) fn new(rate: f32) -> Self {
        Self {
            ticking: ServerTicking::new(rate),
            sprint: None,
        }
    }

    pub fn edit(&mut self, edit: PaceEdit) {
        match edit {
            PaceEdit::StartSprint { .. } => {
                self.sprint = Some(SprintEnd {
                    frozen: self.ticking.frozen,
                });
                self.ticking.frozen = false;
            }
            PaceEdit::StopSprint => self.stop_sprint(),
            PaceEdit::TickRate { rate } => self.ticking.tick_rate = rate,
            PaceEdit::Freeze => {
                self.stop_sprint();
                self.ticking.steps = 0;
                self.ticking.frozen = true;
            }
            PaceEdit::Unfreeze => {
                self.ticking.frozen = false;
                if let Some(end) = &mut self.sprint {
                    end.frozen = false;
                }
            }
            PaceEdit::Step { ticks } => self.ticking.steps = ticks,
            PaceEdit::StopStep => self.ticking.steps = 0,
        }
    }

    fn stop_sprint(&mut self) {
        if let Some(end) = self.sprint.take() {
            self.ticking.frozen = end.frozen;
        }
    }

    #[must_use]
    pub fn rate(self) -> f32 {
        self.ticking.tick_rate
    }

    #[must_use]
    pub fn target_nanos(self) -> u64 {
        (1.0e9 / f64::from(self.ticking.tick_rate)) as u64
    }

    #[must_use]
    pub fn is_frozen(self) -> bool {
        self.ticking.frozen
    }

    #[must_use]
    pub fn is_sprinting(self) -> bool {
        self.sprint.is_some()
    }

    #[must_use]
    pub fn steps(self) -> u64 {
        self.ticking.steps
    }

    #[must_use]
    pub fn runs_normally(self) -> bool {
        self.ticking.runs()
    }
}

#[must_use]
pub fn tick_runs_normally(state: Option<Res<TickState>>) -> bool {
    state.is_none_or(|state| state.ticking.runs())
}
