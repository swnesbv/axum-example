//! Совместимый модуль: модель комментария унифицирована в models.rs
//! (единый Cmt содержит и `name`, и `name_id`), отдельные id-модели больше
//! не нужны. Реэкспорт сохраняет прежние пути импорта
//! (`comments::models_id::{Cmt, FormComment, ...}`) для внешнего кода.

pub use super::models::{Cmt, FormComment, FormJson, FormUpdateCmt, JsCmt, JsVecCmt, VecCmt};