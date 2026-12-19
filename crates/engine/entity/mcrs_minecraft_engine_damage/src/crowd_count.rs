use mcrs_minecraft_entity_key::EntityUuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seat {
    Free,
    Passenger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrowdMember {
    pub key: EntityUuid,
    pub seat: Seat,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crowd<'a> {
    pub members: &'a [CrowdMember],
    pub candidates: u32,
    pub free: u32,
    pub limit: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CrowdCount {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) candidates: u32,
    pub(crate) free: u32,
    pub(crate) limit: i64,
}

impl CrowdCount {
    pub(crate) fn overcrowded(
        &self,
        members: &[CrowdMember],
        own: EntityUuid,
        dead: &[EntityUuid],
    ) -> bool {
        let mut count = i64::from(self.candidates);
        let mut free = i64::from(self.free);
        let listed = members.get(self.start..self.end).unwrap_or_default();
        for member in listed {
            if member.key < own && dead.contains(&member.key) {
                count -= 1;
                free -= i64::from(member.seat == Seat::Free);
            }
        }
        count > self.limit && free > self.limit
    }
}
