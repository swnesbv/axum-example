pub fn partials() -> Vec<(&'static str, &'static str)> {
    vec![
        ("base", include_str!("../../tps/base.html")),
        ("navbar", include_str!("../../tps/element/navbar.html")),
        ("rq_user", include_str!("../../tps/element/rq_user.html")),
        (
            "completed",
            include_str!("../../tps/element/completed.html"),
        ),
        (
            "created_updated",
            include_str!("../../tps/element/created_updated.html"),
        ),
        ("comments", include_str!("../../tps/element/comments.html")),
        (
            "export_csv",
            include_str!("../../tps/element/export_csv.html"),
        ),
    ]
}
