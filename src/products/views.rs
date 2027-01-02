//! Чтение products: один маппер строки по ИМЕНАМ колонок (порядок не важен),
//! комментарии — единым read_comments из колонки comments JSONB.

use tokio_postgres::Row;

use crate::{
    comments::views::read_comments,
    common::PgPool,
    products::models::{FormSelect, Products},
};

/// Единый маппер строки products.
fn row_products(i: &Row) -> Products {
    Products {
        id: i.get("id"),
        user_id: i.get("user_id"),
        title: i.get("title"),
        description: i.get("description"),
        categories: i.get("categories"),
        cts: i.get("cts"),
        amount: i.get("amount"),
        price: i.get("price"),
        img: i.get("img"),
        completed: i.get("completed"),
        comments: read_comments(i).unwrap_or_default(),
        created_at: i.get("created_at"),
        updated_at: i.get("updated_at"),
    }
}

pub async fn user_products(pool: PgPool, user_id: i32) -> Result<Vec<Products>, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let rows = pg
        .query("SELECT * FROM products WHERE user_id=$1;", &[&user_id])
        .await
        .map_err(|e| Some(e.to_string()))?;
    Ok(rows.iter().map(row_products).collect())
}

pub async fn all_products(pool: PgPool) -> Result<Vec<Products>, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let rows = pg
        .query("SELECT * FROM products;", &[])
        .await
        .map_err(|e| Some(e.to_string()))?;
    Ok(rows.iter().map(row_products).collect())
}

pub async fn id_products(pool: PgPool, id: i32) -> Result<Products, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let row = pg
        .query_one("SELECT * FROM products WHERE id=$1;", &[&id])
        .await
        .map_err(|e| Some(e.to_string()))?;
    Ok(row_products(&row))
}

pub async fn form_on_off(f: FormSelect) -> Vec<String> {
    f.on_off
        .iter()
        .zip(f.categories.iter())
        .filter(|(c, _)| c.as_str() == "1")
        .map(|(_, d)| d.to_owned())
        .collect()
}

pub async fn i_categories(
    pool: PgPool,
    a: Option<&str>,
    b: Option<&str>,
    c: Option<&str>,
    d: Option<&str>,
) -> Result<Vec<Products>, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let rows = pg
        .query(
            "SELECT * FROM products WHERE categories && ARRAY[$1,$2,$3,$4]::TEXT[]",
            &[&a, &b, &c, &d],
        )
        .await
        .map_err(|e| Some(e.to_string()))?;
    Ok(rows.iter().map(row_products).collect())
}

pub async fn i_cts(pool: PgPool, i: Option<Vec<String>>) -> Result<Vec<Products>, Option<String>> {
    let pg = pool.get().await.map_err(|e| Some(e.to_string()))?;
    let rows = pg
        .query("SELECT * FROM products WHERE $1 @> cts;", &[&i.as_deref()])
        .await
        .map_err(|e| Some(e.to_string()))?;
    Ok(rows.iter().map(row_products).collect())
}
