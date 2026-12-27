use uchat_model::request::{clamp_after_limit, DEFAULT_AFTER_LIMIT, MAX_AFTER_LIMIT};

#[test]
fn after_limit_is_clamped() {
    assert_eq!(clamp_after_limit(0), 1);
    assert_eq!(clamp_after_limit(1), 1);
    assert_eq!(clamp_after_limit(200), 200);
    assert_eq!(clamp_after_limit(DEFAULT_AFTER_LIMIT), DEFAULT_AFTER_LIMIT);
    assert_eq!(clamp_after_limit(u32::MAX), MAX_AFTER_LIMIT);
}
