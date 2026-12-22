#[must_use]
pub const fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}

#[must_use]
pub fn common_side(sides: impl IntoIterator<Item = u32>, limit: u32) -> u32 {
    let mut largest = 1;
    let mut whole = Some(1);
    for side in sides {
        let side = side.max(1);
        largest = side.max(largest);
        whole = whole
            .and_then(|common: u32| (common / gcd(common, side)).checked_mul(side))
            .filter(|common| *common <= limit);
    }
    whole.unwrap_or(largest)
}
