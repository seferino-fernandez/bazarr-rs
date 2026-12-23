use bazarr_core::models::Paging;

/// The paging a list tool sends upstream when `page` and `page_size` are
/// omitted.
pub(super) const FIRST_PAGE: Paging = Paging {
    start: Some(0),
    length: Some(25),
};
