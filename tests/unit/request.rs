use super::*;

#[test]
fn home_queries_accept_only_pages_that_exist() {
    let phone = HomeQuery::new;
    for valid in [
        HomeQuery::default(),
        phone(Category::Tools),
        phone(Category::Family).age(AgeRange::NineAndUp),
        phone(Category::custom("FAMILY").unwrap()).age(AgeRange::NineAndUp),
        phone(Category::Application).device(DeviceType::Watch),
        phone(Category::Game).device(DeviceType::Xr),
        phone(Category::Game).device(DeviceType::Pc),
    ] {
        assert!(valid.validate().is_ok(), "{valid:?}");
    }
    for invalid in [
        HomeQuery::default().limit(0),
        HomeQuery::default().age(AgeRange::NineAndUp),
        phone(Category::Tools).device(DeviceType::Tv),
        phone(Category::Family).device(DeviceType::Tablet),
        phone(Category::Application).device(DeviceType::Pc),
        phone(Category::Game)
            .device(DeviceType::Tv)
            .age(AgeRange::NineAndUp),
    ] {
        let error = invalid.validate().unwrap_err();
        assert_eq!(error.kind(), crate::ErrorKind::InvalidInput, "{invalid:?}");
    }
}
