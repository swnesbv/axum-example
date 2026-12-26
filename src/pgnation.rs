use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Pagination {
    pub current_page: i64,
    pub previous_page: i64,
    pub next_page: i64,
    pub total_pages: i64,
    pub per_page: i64,
    pub total_records: i64,
}

impl Pagination {
    pub fn new(
        current_page: i64,
        per_page: i64,
        total_pages: i64,
        total_records: i64,
    ) -> Pagination {
        let previous_page = if current_page > 1 {
            current_page - 1
        } else {
            1
        };
        // FIX: убрана мёртвая ветка `else if current_page < total_pages`
        let next_page = if current_page < total_pages {
            current_page + 1
        } else {
            current_page
        };
        Pagination {
            current_page,
            previous_page,
            next_page,
            total_pages,
            per_page,
            total_records,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Paginate {
    pub p: Pagination,
    pub offset: i64,
}

impl Paginate {
    pub fn new(
        current_page: i64,
        per_page: i64,
        per_page_limit: i64,
        total_records: i64,
    ) -> Paginate {
        let per_page_limit = if per_page_limit > 0 {
            per_page_limit
        } else {
            10
        };
        let per_page = per_page.clamp(1, per_page_limit);
        let total_records = total_records.max(0);
        // FIX: целочисленный ceil вместо f64 (без потери точности)
        let total_pages = if total_records > 0 {
            (total_records + per_page - 1) / per_page
        } else {
            0
        };
        let current_page = current_page.max(1);
        let current_page = if total_pages > 0 {
            current_page.min(total_pages)
        } else {
            current_page
        };
        let offset = per_page * (current_page - 1);
        let p = Pagination::new(current_page, per_page, total_pages, total_records);
        Paginate { p, offset }
    }
}
