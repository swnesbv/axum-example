use crate::util::dt;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Default, Debug, Clone, Deserialize, Serialize, PartialEq, PartialOrd, Ord, Eq)]
pub struct Cmt {
    pub id: String,
    pub user_id: i32,
    pub tab_id: i32,
    pub email: String,
    pub name_id: i32,
    pub msg: String,
    pub completed: bool,
    #[serde(with = "dt")]
    pub created_at: DateTime<Utc>,
    #[serde(with = "dt::option", default)]
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Default, Debug, Clone, Deserialize, Serialize, PartialEq, PartialOrd, Ord, Eq)]
pub struct JsCmt {
    pub id: i32,
    pub to_id: i32,
    pub user_id: i32,
    pub tab_id: i32,
    pub email: String,
    pub name_id: i32,
    pub msg: String,
    pub completed: bool,
	#[serde(with = "dt")]
	pub created_at: DateTime<Utc>,
	#[serde(with = "dt::option", default)]
	pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Default, Debug, Clone, Deserialize, Serialize)]
pub struct JsonComment {
    pub comments: Option<Value>,
}

#[derive(Default, Debug, Clone, Deserialize, Serialize)]
pub struct JsVecCmt {
    pub comments: Vec<JsCmt>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct FormJson {
    pub msg: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct FormComment {
    pub to_id: Option<i32>,
    #[serde(default)]
    pub len_cmt: i32,
    pub comment: Option<String>,
}
#[derive(Default, Debug, Clone, Deserialize, Serialize, PartialEq, PartialOrd, Ord, Eq)]
pub struct UpCmt {
    pub msg: String,
    pub completed: bool,
    #[serde(with = "dt::option", default)]
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Default, Debug, Clone, Deserialize, Serialize)]
pub struct Comment {
    pub comments: Option<Vec<Value>>,
}
#[derive(Default, Debug, Clone, Deserialize, Serialize)]
pub struct VecCmt {
    pub comments: Vec<Cmt>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct FormUpdateCmt {
    pub msg: Option<String>,
    pub completed: Option<String>,
}
