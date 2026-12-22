use crate::records::{CullRecord, ScatterEntry, StateRecord};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecordRange<R> {
    pub first: u32,
    pub records: Vec<R>,
}

#[derive(Clone, Copy, Debug)]
pub struct SlotRecords<'a> {
    pub slot_capacity: u32,
    pub slot_count: u32,
    pub input_values: u32,
    pub ticks: &'a [ScatterEntry],
    pub culls: &'a [RecordRange<CullRecord>],
    pub states: &'a [RecordRange<StateRecord>],
    pub inputs: &'a [RecordRange<f32>],
}
