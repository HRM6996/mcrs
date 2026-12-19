use crate::WriterKey;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RequestOrder {
    Keyed(WriterKey),
    Arrival,
}

pub fn sort_requests<T, K: Ord>(requests: &mut [T], order: impl Fn(&T) -> (K, RequestOrder)) {
    requests.sort_by_key(order);
}
