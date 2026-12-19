use mcrs_minecraft_entity_key::{EntityUuid, RequestOrder, WriterKey, sort_requests};

#[test]
fn the_sort_groups_by_target_and_puts_keyed_requests_first_in_key_order() {
    let entity = |key| {
        RequestOrder::Keyed(WriterKey::Entity {
            key: EntityUuid::from_u128(key),
        })
    };
    let mut requests = [
        (2, RequestOrder::Arrival, 'a'),
        (1, RequestOrder::Arrival, 'b'),
        (1, entity(9), 'c'),
        (2, entity(3), 'd'),
        (1, RequestOrder::Arrival, 'e'),
        (1, entity(4), 'f'),
        (
            1,
            RequestOrder::Keyed(WriterKey::Command { sequence: 0 }),
            'g',
        ),
    ];
    sort_requests(&mut requests, |&(target, order, _)| (target, order));
    let applied: String = requests.iter().map(|&(.., name)| name).collect();
    assert_eq!(applied, "gfcbeda");
}
