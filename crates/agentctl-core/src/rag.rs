use crate::error::Result;
use crate::models::{RagQueryRequest, RagQueryResponse, RagResult};
use crate::provider::{self, ResolvedProvider};
use crate::store::Store;
use uuid::Uuid;

pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let norm_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let norm_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm_a == 0.0 || norm_b == 0.0 {
        return 0.0;
    }
    dot / (norm_a * norm_b)
}

pub fn keyword_score(query: &str, content: &str) -> f32 {
    let query_lower = query.to_lowercase();
    let q_words: Vec<&str> = query_lower.split_whitespace().collect();
    if q_words.is_empty() {
        return 0.0;
    }
    let content_lower = content.to_lowercase();
    let matches = q_words
        .iter()
        .filter(|w| content_lower.contains(*w))
        .count();
    matches as f32 / q_words.len() as f32
}

pub async fn query_collection(
    store: &Store,
    collection_id: Uuid,
    req: RagQueryRequest,
    resolved: &ResolvedProvider,
    embedding_model: &str,
) -> Result<RagQueryResponse> {
    let top_k = req.top_k.unwrap_or(5);
    let docs = store.get_document_embeddings(collection_id)?;

    let results = if docs.is_empty() {
        keyword_search(store, collection_id, &req.query, top_k)?
    } else {
        let query_emb =
            provider::embed(resolved, embedding_model, std::slice::from_ref(&req.query))
                .await?
                .into_iter()
                .next()
                .unwrap_or_else(|| provider::simple_hash_embedding(&req.query, 128));

        let mut scored: Vec<RagResult> = docs
            .iter()
            .map(|(id, content, emb)| {
                let doc = store.get_document_by_id(*id).ok();
                RagResult {
                    document_id: *id,
                    source: doc.as_ref().map(|d| d.source.clone()).unwrap_or_default(),
                    content: content.clone(),
                    score: cosine_similarity(&query_emb, emb),
                }
            })
            .collect();
        scored.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        scored.truncate(top_k);
        scored
    };

    Ok(RagQueryResponse { results })
}

fn keyword_search(
    store: &Store,
    collection_id: Uuid,
    query: &str,
    top_k: usize,
) -> Result<Vec<RagResult>> {
    let docs = store.list_documents(collection_id)?;
    let mut scored: Vec<RagResult> = docs
        .into_iter()
        .map(|d| RagResult {
            document_id: d.id,
            source: d.source.clone(),
            content: d.content.clone(),
            score: keyword_score(query, &d.content),
        })
        .collect();
    scored.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    scored.truncate(top_k);
    Ok(scored)
}

pub async fn index_collection(
    store: &Store,
    collection_id: Uuid,
    resolved: &ResolvedProvider,
    embedding_model: &str,
) -> Result<usize> {
    let pending = store.get_documents_without_embeddings(collection_id)?;
    if pending.is_empty() {
        return Ok(0);
    }
    let texts: Vec<String> = pending.iter().map(|(_, c)| c.clone()).collect();
    let embeddings = provider::embed(resolved, embedding_model, &texts).await?;
    for ((doc_id, _), emb) in pending.iter().zip(embeddings) {
        store.update_document_embedding(*doc_id, emb)?;
    }
    Ok(pending.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cosine_identical_vectors() {
        let v = vec![1.0, 0.0, 0.0];
        assert!((cosine_similarity(&v, &v) - 1.0).abs() < 0.001);
    }

    #[test]
    fn keyword_score_matches() {
        let score = keyword_score("rust programming", "Rust is a systems programming language");
        assert!(score > 0.0);
    }
}
