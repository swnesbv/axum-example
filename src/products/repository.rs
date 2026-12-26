use crate::{common::PgPool, products::models::ProductsSlider};
use serde_json::Value;

fn to_vec(v: Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

pub async fn slider_products(
    pool: PgPool,
    to_product: i32,
) -> Result<ProductsSlider, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let i = pg
        .query_one("SELECT * FROM slider WHERE to_product=$1;", &[&to_product])
        .await
        .map_err(|e| Some(e.to_string()))?;
    // FIX: from_value вместо to_string+from_str и unwrap; try_get для nullable to_product
    Ok(ProductsSlider {
        id: i.get("id"),
        user_id: i.get("user_id"),
        to_product: i
            .try_get::<_, Option<i32>>("to_product")
            .map_err(|e| Some(e.to_string()))?
            .unwrap_or(0),
        title: to_vec(i.get("title")),
        description: to_vec(i.get("description")),
        img: to_vec(i.get("img")),
        completed: i.get("completed"),
        created_at: i.get("created_at"),
        updated_at: i.get("updated_at"),
    })
}
