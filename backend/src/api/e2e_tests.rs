use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Multipart, Path, State as AxumState};
use axum::http::HeaderMap;
use axum::response::Html;
use axum::routing::{get, post};
use axum::{Json, Router};
use reqwest::{header, multipart, Client, Method, StatusCode};
use serde_json::{json, Value};
use tokio::task::JoinHandle;
use uuid::Uuid;

use crate::agents::AgentToolkit;
use crate::api::outfits::ReferenceImageResponse;
use crate::api::{build_router, AppState};
use crate::config::{
    AppConfig, DEFAULT_GEMINI_MODEL, DEFAULT_HTTP_TIMEOUT_SECS, DEFAULT_MAX_UPLOAD_BYTES,
};
use crate::jobs::manager::JobManager;
use crate::models::garment::{Garment, GarmentCategory, Season};
use crate::models::job::{ApiErrorResponse, JobAcceptedResponse, JobState, JobStatus};
use crate::models::outfit::{OutfitProposal, OutfitRequest};
use crate::models::search::{FoundItem, SearchMode, SearchRequest};
use crate::storage::auth_store::{AuthResponse, AuthStore, AuthUser};
use crate::storage::cache::DiskCache;
use crate::storage::json_store::JsonStore;
use crate::storage::seed::seed_closet_if_empty;
use crate::tools::gemini::GeminiClient;
use crate::tools::remove_bg::RemoveBgClient;
use crate::tools::serper::SerperClient;

const LAN_ALLOWED_ORIGINS: &str = "http://localhost:5173, http://192.168.1.50:5173";
const POLL_ATTEMPTS: usize = 40;
const POLL_DELAY_MS: u64 = 25;

fn sample_png() -> Vec<u8> {
    vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00]
}

fn test_client() -> Client {
    Client::builder()
        .no_proxy()
        .build()
        .expect("debe construir cliente HTTP de pruebas")
}

async fn spawn_full_server() -> (String, PathBuf, JoinHandle<()>) {
    let data_dir = std::env::temp_dir().join(format!("wybie_e2e_test_{}", Uuid::new_v4()));
    let config = AppConfig {
        host: "127.0.0.1".to_string(),
        port: 0,
        mock_mode: true,
        data_dir: data_dir.clone(),
        max_upload_bytes: DEFAULT_MAX_UPLOAD_BYTES,
        http_timeout_secs: DEFAULT_HTTP_TIMEOUT_SECS,
        frontend_origin: LAN_ALLOWED_ORIGINS.to_string(),
        gemini_api_key: None,
        gemini_model: DEFAULT_GEMINI_MODEL.to_string(),
        remove_bg_api_key: None,
        serper_api_key: None,
    };

    let store = JsonStore::new(&config.data_dir);
    seed_closet_if_empty(&store)
        .await
        .expect("debe sembrar clóset inicial");

    let agents = AgentToolkit::from_config(&config);
    let state = AppState {
        store,
        auth: AuthStore::new(&config.data_dir),
        cache: DiskCache::new(&config.data_dir),
        jobs: JobManager::new(),
        agents,
        config,
    };

    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("debe enlazar puerto efímero");
    let addr = listener.local_addr().expect("debe obtener dirección local");
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    (format!("http://{addr}"), data_dir, handle)
}

async fn cleanup(data_dir: PathBuf, handle: JoinHandle<()>) {
    handle.abort();
    let _ = tokio::fs::remove_dir_all(&data_dir).await;
}

async fn poll_job_completed(client: &Client, base_url: &str, job_id: &str) -> JobState {
    for _ in 0..POLL_ATTEMPTS {
        let res = client
            .get(format!("{base_url}/api/jobs/{job_id}"))
            .send()
            .await
            .expect("GET /api/jobs/{id} debe responder");
        assert_eq!(res.status(), StatusCode::OK);
        let state: JobState = res.json().await.expect("JobState válido");
        match state.status {
            JobStatus::Completed => return state,
            JobStatus::Failed => panic!("job falló inesperadamente: {:?}", state.error),
            JobStatus::Queued | JobStatus::Processing => {
                tokio::time::sleep(Duration::from_millis(POLL_DELAY_MS)).await;
            }
        }
    }
    panic!("job {job_id} no completó a tiempo");
}

#[tokio::test]
async fn e2e_full_closet_search_and_outfits_flow() {
    let (base_url, data_dir, handle) = spawn_full_server().await;
    let client = test_client();

    // 1. Health + CORS multi-origen LAN
    let health_res = client
        .get(format!("{base_url}/api/health"))
        .header(header::ORIGIN, "http://192.168.1.50:5173")
        .send()
        .await
        .expect("GET /api/health debe responder");
    assert_eq!(health_res.status(), StatusCode::OK);
    assert_eq!(
        health_res
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .and_then(|v| v.to_str().ok()),
        Some("http://192.168.1.50:5173")
    );
    let health: Value = health_res.json().await.expect("JSON de health válido");
    assert_eq!(health["status"], "ok");
    assert_eq!(health["mock_mode"], true);

    // 2. Clóset inicial sembrado (5 prendas)
    let initial: Vec<Garment> = client
        .get(format!("{base_url}/api/garments"))
        .send()
        .await
        .expect("GET /api/garments debe responder")
        .json()
        .await
        .expect("Garment[] válido");
    assert_eq!(initial.len(), 5);

    // 3. Subir prenda + ServeDir (/uploads/raw y /uploads/clean)
    let upload_form = multipart::Form::new().part(
        "file",
        multipart::Part::bytes(sample_png()).file_name("chaqueta.png"),
    );
    let upload_res = client
        .post(format!("{base_url}/api/garments/upload"))
        .multipart(upload_form)
        .send()
        .await
        .expect("POST /api/garments/upload debe responder");
    assert_eq!(upload_res.status(), StatusCode::ACCEPTED);
    let upload_job: JobAcceptedResponse = upload_res.json().await.expect("JobAcceptedResponse");
    let upload_done = poll_job_completed(&client, &base_url, &upload_job.job_id).await;
    let uploaded: Garment =
        serde_json::from_value(upload_done.result.expect("result")).expect("Garment válido");

    let raw_res = client
        .get(format!("{base_url}{}", uploaded.original_url))
        .send()
        .await
        .expect("GET original_url");
    assert_eq!(raw_res.status(), StatusCode::OK);
    let clean_res = client
        .get(format!("{base_url}{}", uploaded.image_url))
        .send()
        .await
        .expect("GET image_url");
    assert_eq!(clean_res.status(), StatusCode::OK);

    // 4. Renombrar prenda con PATCH
    let patch_res = client
        .patch(format!("{base_url}/api/garments/{}", uploaded.id))
        .json(&json!({ "name": "Chaqueta editorial azul" }))
        .send()
        .await
        .expect("PATCH /api/garments/{id}");
    assert_eq!(patch_res.status(), StatusCode::OK);
    let patched: Garment = patch_res.json().await.expect("Garment actualizado");
    assert_eq!(patched.name, "Chaqueta editorial azul");

    // 5. Importar prenda desde URL (from-url)
    let from_url_res = client
        .post(format!("{base_url}/api/garments/from-url"))
        .json(&json!({
            "image_url": "https://cdn.tienda.example/abrigo.png",
            "title_hint": "Abrigo largo"
        }))
        .send()
        .await
        .expect("POST /api/garments/from-url");
    assert_eq!(from_url_res.status(), StatusCode::ACCEPTED);
    let from_url_job: JobAcceptedResponse = from_url_res.json().await.expect("job_id");
    poll_job_completed(&client, &base_url, &from_url_job.job_id).await;

    let after_import: Vec<Garment> = client
        .get(format!("{base_url}/api/garments"))
        .send()
        .await
        .expect("GET /api/garments")
        .json()
        .await
        .expect("Garment[]");
    assert_eq!(after_import.len(), 7);
    let closet_ids: HashSet<String> = after_import.iter().map(|g| g.id.clone()).collect();

    // 6. Búsqueda en los 3 modos (text, link, image)
    let text_res = client
        .post(format!("{base_url}/api/search"))
        .json(&SearchRequest {
            mode: SearchMode::Text,
            query: "mocasines negros".to_string(),
        })
        .send()
        .await
        .expect("POST /api/search text");
    assert_eq!(text_res.status(), StatusCode::ACCEPTED);
    let text_job: JobAcceptedResponse = text_res.json().await.expect("job_id");
    let text_done = poll_job_completed(&client, &base_url, &text_job.job_id).await;
    let text_items: Vec<FoundItem> =
        serde_json::from_value(text_done.result.expect("result")).expect("FoundItem[]");
    assert_eq!(text_items.len(), 3);

    let link_res = client
        .post(format!("{base_url}/api/search"))
        .json(&SearchRequest {
            mode: SearchMode::Link,
            query: "https://tienda.example/item/1".to_string(),
        })
        .send()
        .await
        .expect("POST /api/search link");
    assert_eq!(link_res.status(), StatusCode::ACCEPTED);
    let link_job: JobAcceptedResponse = link_res.json().await.expect("job_id");
    let link_done = poll_job_completed(&client, &base_url, &link_job.job_id).await;
    let link_items: Vec<FoundItem> =
        serde_json::from_value(link_done.result.expect("result")).expect("FoundItem[]");
    assert_eq!(link_items.len(), 1);

    let img_form = multipart::Form::new().part(
        "file",
        multipart::Part::bytes(sample_png()).file_name("ref.png"),
    );
    let img_res = client
        .post(format!("{base_url}/api/search"))
        .multipart(img_form)
        .send()
        .await
        .expect("POST /api/search image");
    assert_eq!(img_res.status(), StatusCode::ACCEPTED);
    let img_job: JobAcceptedResponse = img_res.json().await.expect("job_id");
    let img_done = poll_job_completed(&client, &base_url, &img_job.job_id).await;
    let img_items: Vec<FoundItem> =
        serde_json::from_value(img_done.result.expect("result")).expect("FoundItem[]");
    assert_eq!(img_items.len(), 3);

    // 7. Subir imagen de referencia para outfits + ServeDir
    let ref_form = multipart::Form::new().part(
        "file",
        multipart::Part::bytes(sample_png()).file_name("inspo.png"),
    );
    let ref_res = client
        .post(format!("{base_url}/api/outfits/reference"))
        .multipart(ref_form)
        .send()
        .await
        .expect("POST /api/outfits/reference");
    assert_eq!(ref_res.status(), StatusCode::OK);
    let ref_body: ReferenceImageResponse = ref_res.json().await.expect("ReferenceImageResponse");
    assert!(ref_body.image_url.starts_with("/uploads/raw/"));
    let ref_static = client
        .get(format!("{base_url}{}", ref_body.image_url))
        .send()
        .await
        .expect("GET reference image");
    assert_eq!(ref_static.status(), StatusCode::OK);

    // 8. Generar outfits con ancla y referencia + listar outfits
    let gen_res = client
        .post(format!("{base_url}/api/outfits/generate"))
        .json(&OutfitRequest {
            anchor_garment_ids: vec![uploaded.id.clone()],
            occasion: "oficina creativa".to_string(),
            season: Season::Otono,
            style: "editorial".to_string(),
            reference_image_url: Some(ref_body.image_url),
        })
        .send()
        .await
        .expect("POST /api/outfits/generate");
    assert_eq!(gen_res.status(), StatusCode::ACCEPTED);
    let gen_job: JobAcceptedResponse = gen_res.json().await.expect("job_id");
    let gen_done = poll_job_completed(&client, &base_url, &gen_job.job_id).await;
    let generated: Vec<OutfitProposal> =
        serde_json::from_value(gen_done.result.expect("result")).expect("OutfitProposal[]");
    assert_eq!(generated.len(), 2);
    for proposal in &generated {
        assert!(proposal.garment_ids.contains(&uploaded.id));
        assert!(proposal
            .garment_ids
            .iter()
            .all(|id| closet_ids.contains(id)));
    }

    let outfits_list: Vec<OutfitProposal> = client
        .get(format!("{base_url}/api/outfits"))
        .send()
        .await
        .expect("GET /api/outfits")
        .json()
        .await
        .expect("OutfitProposal[]");
    assert_eq!(outfits_list.len(), 2);

    // 9. Eliminar prenda + idempotencia 404 + conteo final
    let del_res = client
        .delete(format!("{base_url}/api/garments/{}", uploaded.id))
        .send()
        .await
        .expect("DELETE /api/garments/{id}");
    assert_eq!(del_res.status(), StatusCode::NO_CONTENT);

    let del_again = client
        .delete(format!("{base_url}/api/garments/{}", uploaded.id))
        .send()
        .await
        .expect("DELETE duplicado");
    assert_eq!(del_again.status(), StatusCode::NOT_FOUND);

    let final_garments: Vec<Garment> = client
        .get(format!("{base_url}/api/garments"))
        .send()
        .await
        .expect("GET /api/garments final")
        .json()
        .await
        .expect("Garment[]");
    assert_eq!(final_garments.len(), 6);

    cleanup(data_dir, handle).await;
}

#[tokio::test]
async fn e2e_cors_preflight_and_frontier_validation() {
    let (base_url, data_dir, handle) = spawn_full_server().await;
    let client = test_client();

    // 1. CORS preflight OPTIONS
    let preflight = client
        .request(Method::OPTIONS, format!("{base_url}/api/garments"))
        .header(header::ORIGIN, "http://localhost:5173")
        .header(header::ACCESS_CONTROL_REQUEST_METHOD, "PATCH")
        .send()
        .await
        .expect("OPTIONS /api/garments");
    assert_eq!(preflight.status(), StatusCode::OK);
    assert_eq!(
        preflight
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .and_then(|v| v.to_str().ok()),
        Some("http://localhost:5173")
    );

    // 2. Bytes corruptos en upload
    let bad_form = multipart::Form::new().part(
        "file",
        multipart::Part::bytes(b"no-soy-imagen".to_vec()).file_name("fake.jpg"),
    );
    let bad_upload = client
        .post(format!("{base_url}/api/garments/upload"))
        .multipart(bad_form)
        .send()
        .await
        .expect("POST upload corrupto");
    assert_eq!(bad_upload.status(), StatusCode::BAD_REQUEST);
    let err_body: ApiErrorResponse = bad_upload.json().await.expect("ApiErrorResponse");
    assert!(!err_body.error.is_empty());

    // 3. Search JSON con mode=image
    let bad_search = client
        .post(format!("{base_url}/api/search"))
        .json(&json!({ "mode": "image", "query": "algo" }))
        .send()
        .await
        .expect("POST search mode=image sin multipart");
    assert_eq!(bad_search.status(), StatusCode::BAD_REQUEST);

    // 4. Outfit reference_image_url con path traversal
    let bad_outfit = client
        .post(format!("{base_url}/api/outfits/generate"))
        .json(&json!({
            "anchor_garment_ids": [],
            "occasion": "diario",
            "season": "primavera",
            "style": "casual",
            "reference_image_url": "/uploads/../secret.txt"
        }))
        .send()
        .await
        .expect("POST outfit con path traversal");
    assert_eq!(bad_outfit.status(), StatusCode::BAD_REQUEST);

    // 5. From-URL con esquema javascript:
    let bad_from_url = client
        .post(format!("{base_url}/api/garments/from-url"))
        .json(&json!({ "image_url": "javascript:alert(1)" }))
        .send()
        .await
        .expect("POST from-url inválido");
    assert_eq!(bad_from_url.status(), StatusCode::BAD_REQUEST);

    cleanup(data_dir, handle).await;
}

#[tokio::test]
async fn e2e_multi_user_auth_and_isolated_closets() {
    let (base_url, data_dir, handle) = spawn_full_server().await;
    let client = test_client();

    // 1. Registro de Ana + verificación de /api/auth/me
    let ana_reg_res = client
        .post(format!("{base_url}/api/auth/register"))
        .json(&json!({
            "name": "Ana",
            "email": "ana@wybie.app",
            "password": "password123"
        }))
        .send()
        .await
        .expect("POST /api/auth/register Ana");
    assert_eq!(ana_reg_res.status(), StatusCode::CREATED);
    let ana_auth: AuthResponse = ana_reg_res.json().await.expect("AuthResponse Ana");

    let me_res = client
        .get(format!("{base_url}/api/auth/me"))
        .bearer_auth(&ana_auth.token)
        .send()
        .await
        .expect("GET /api/auth/me Ana");
    assert_eq!(me_res.status(), StatusCode::OK);
    let me_user: AuthUser = me_res.json().await.expect("AuthUser Ana");
    assert_eq!(me_user, ana_auth.user);

    // 2. Creación de prenda desde URL con token de Ana + polling
    let from_url_res = client
        .post(format!("{base_url}/api/garments/from-url"))
        .bearer_auth(&ana_auth.token)
        .json(&json!({
            "image_url": "https://cdn.tienda.example/blusa-ana.png",
            "title_hint": "Blusa seda Ana"
        }))
        .send()
        .await
        .expect("POST /api/garments/from-url Ana");
    assert_eq!(from_url_res.status(), StatusCode::ACCEPTED);
    let from_url_job: JobAcceptedResponse = from_url_res.json().await.expect("job_id Ana");
    poll_job_completed(&client, &base_url, &from_url_job.job_id).await;

    let ana_garments: Vec<Garment> = client
        .get(format!("{base_url}/api/garments"))
        .bearer_auth(&ana_auth.token)
        .send()
        .await
        .expect("GET /api/garments Ana")
        .json()
        .await
        .expect("Garment[] Ana");
    assert_eq!(ana_garments.len(), 1);
    assert_eq!(ana_garments[0].name, "Blusa seda Ana");

    // 3. Registro de Luis + clóset aislado vacío
    let luis_reg_res = client
        .post(format!("{base_url}/api/auth/register"))
        .json(&json!({
            "name": "Luis",
            "email": "luis@wybie.app",
            "password": "password456"
        }))
        .send()
        .await
        .expect("POST /api/auth/register Luis");
    assert_eq!(luis_reg_res.status(), StatusCode::CREATED);
    let luis_auth: AuthResponse = luis_reg_res.json().await.expect("AuthResponse Luis");

    let luis_garments: Vec<Garment> = client
        .get(format!("{base_url}/api/garments"))
        .bearer_auth(&luis_auth.token)
        .send()
        .await
        .expect("GET /api/garments Luis")
        .json()
        .await
        .expect("Garment[] Luis");
    assert!(luis_garments.is_empty());

    // 4. Token inválido devuelve 401 en /api/auth/me y /api/garments
    let bad_me = client
        .get(format!("{base_url}/api/auth/me"))
        .bearer_auth("token-invalido")
        .send()
        .await
        .expect("GET /api/auth/me token inválido");
    assert_eq!(bad_me.status(), StatusCode::UNAUTHORIZED);

    let bad_garments = client
        .get(format!("{base_url}/api/garments"))
        .bearer_auth("token-invalido")
        .send()
        .await
        .expect("GET /api/garments token inválido");
    assert_eq!(bad_garments.status(), StatusCode::UNAUTHORIZED);

    // 5. Logout de Ana invalida token viejo y nuevo login conserva su clóset
    let logout_res = client
        .post(format!("{base_url}/api/auth/logout"))
        .bearer_auth(&ana_auth.token)
        .send()
        .await
        .expect("POST /api/auth/logout Ana");
    assert_eq!(logout_res.status(), StatusCode::NO_CONTENT);

    let old_token_me = client
        .get(format!("{base_url}/api/auth/me"))
        .bearer_auth(&ana_auth.token)
        .send()
        .await
        .expect("GET /api/auth/me token revocado");
    assert_eq!(old_token_me.status(), StatusCode::UNAUTHORIZED);

    let relogin_res = client
        .post(format!("{base_url}/api/auth/login"))
        .json(&json!({
            "email": "ana@wybie.app",
            "password": "password123"
        }))
        .send()
        .await
        .expect("POST /api/auth/login Ana");
    assert_eq!(relogin_res.status(), StatusCode::OK);
    let ana_relogin: AuthResponse = relogin_res.json().await.expect("AuthResponse relogin Ana");

    let ana_garments_after: Vec<Garment> = client
        .get(format!("{base_url}/api/garments"))
        .bearer_auth(&ana_relogin.token)
        .send()
        .await
        .expect("GET /api/garments Ana tras relogin")
        .json()
        .await
        .expect("Garment[] Ana tras relogin");
    assert_eq!(ana_garments_after.len(), 1);
    assert_eq!(ana_garments_after[0].name, "Blusa seda Ana");

    cleanup(data_dir, handle).await;
}

#[derive(Clone, Default)]
struct ExternalMockState {
    removebg_calls: Arc<AtomicUsize>,
    gemini_tag_calls: Arc<AtomicUsize>,
    gemini_query_calls: Arc<AtomicUsize>,
    gemini_stylist_calls: Arc<AtomicUsize>,
    serper_shopping_calls: Arc<AtomicUsize>,
    product_html_calls: Arc<AtomicUsize>,
    stylist_saw_ref_image: Arc<AtomicBool>,
}

async fn spawn_mock_external_apis() -> (String, ExternalMockState, JoinHandle<()>) {
    let state = ExternalMockState::default();
    let app = Router::new()
        .route("/removebg", post(mock_removebg_handler))
        .route("/models/{model_action}", post(mock_gemini_handler))
        .route("/serper/shopping", post(mock_serper_shopping_handler))
        .route("/serper/search", post(mock_serper_search_handler))
        .route("/product/gabardina", get(mock_product_html_handler))
        .with_state(state.clone());

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("debe enlazar mock externo");
    let addr = listener.local_addr().expect("debe leer puerto mock externo");
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (format!("http://{addr}"), state, handle)
}

async fn mock_removebg_handler(
    AxumState(state): AxumState<ExternalMockState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> (StatusCode, Vec<u8>) {
    assert_eq!(
        headers.get("X-Api-Key").and_then(|v| v.to_str().ok()),
        Some("test-removebg-key")
    );
    while let Ok(Some(field)) = multipart.next_field().await {
        let _ = field.bytes().await;
    }
    state.removebg_calls.fetch_add(1, Ordering::SeqCst);
    (
        StatusCode::OK,
        vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x01, 0x02, 0x03],
    )
}

async fn mock_gemini_handler(
    AxumState(state): AxumState<ExternalMockState>,
    Path(model_action): Path<String>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    assert_eq!(model_action, "gemini-2.5-flash:generateContent");
    assert_eq!(
        headers.get("x-goog-api-key").and_then(|v| v.to_str().ok()),
        Some("test-gemini-key")
    );
    let prompt = body
        .pointer("/contents/0/parts/0/text")
        .and_then(Value::as_str)
        .unwrap_or("");

    let inner = if prompt.contains("curador editorial") {
        assert_eq!(
            body.pointer("/contents/0/parts/1/inlineData/mimeType"),
            Some(&json!("image/png"))
        );
        state.gemini_tag_calls.fetch_add(1, Ordering::SeqCst);
        json!({
            "name": "Gabardina técnica arena",
            "category": "outerwear",
            "colors": ["arena"],
            "style_tags": ["minimalista", "urbano"],
            "seasons": ["otono", "primavera"]
        })
    } else if prompt.contains("comprador experto") {
        state.gemini_query_calls.fetch_add(1, Ordering::SeqCst);
        json!({ "query": "gabardina tecnica arena" })
    } else {
        state.gemini_stylist_calls.fetch_add(1, Ordering::SeqCst);
        let saw_ref = body.pointer("/contents/0/parts/1/inlineData/mimeType")
            == Some(&json!("image/png"))
            && body
                .pointer("/contents/0/parts/1/inlineData/data")
                .and_then(Value::as_str)
                .is_some_and(|s| !s.is_empty());
        state.stylist_saw_ref_image.store(saw_ref, Ordering::SeqCst);
        let ids = extract_inventory_ids(prompt);
        assert!(ids.len() >= 2);
        json!({
            "outfits": [{
                "title": "Look técnico minimalista",
                "garment_ids": [ids[0], "id-alucinado-999", ids[1]],
                "editorial_note": "Capas ligeras para entretiempo.",
                "palette": ["#EAE4DC", "#1C1B1A", "#8B7355"],
                "missing_piece_query": "botines piel negros"
            }]
        })
    };

    (
        StatusCode::OK,
        Json(json!({
            "candidates": [{ "content": { "parts": [{ "text": inner.to_string() }] } }]
        })),
    )
}

fn extract_inventory_ids(prompt: &str) -> Vec<String> {
    let Some((_, rest)) = prompt.split_once("Inventario (JSON): ") else {
        return Vec::new();
    };
    let json_line = rest.lines().next().unwrap_or("[]");
    let items: Vec<Value> = serde_json::from_str(json_line).unwrap_or_default();
    items
        .iter()
        .filter_map(|item| item.get("id").and_then(Value::as_str).map(String::from))
        .collect()
}

async fn mock_serper_shopping_handler(
    AxumState(state): AxumState<ExternalMockState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Json<Value> {
    assert_eq!(
        headers.get("X-API-KEY").and_then(|v| v.to_str().ok()),
        Some("test-serper-key")
    );
    assert_eq!(body["q"].as_str(), Some("gabardina tecnica arena"));
    state.serper_shopping_calls.fetch_add(1, Ordering::SeqCst);
    Json(json!({
        "shopping": [{
            "title": "Gabardina técnica arena",
            "source": "Atelier Local",
            "price": "$2,190 MXN",
            "imageUrl": "https://cdn.tienda.example/gabardina.jpg",
            "link": "https://tienda.example/gabardina"
        }]
    }))
}

async fn mock_serper_search_handler() -> Json<Value> {
    Json(json!({ "organic": [] }))
}

async fn mock_product_html_handler(
    AxumState(state): AxumState<ExternalMockState>,
) -> Html<String> {
    state.product_html_calls.fetch_add(1, Ordering::SeqCst);
    Html(
        r#"<html><head>
            <meta property="og:title" content="Gabardina Impermeable Arena">
            <meta property="og:image" content="/assets/gabardina-og.jpg">
            <meta property="og:site_name" content="Tienda Local">
            <meta property="product:price:amount" content="2190.00">
            <meta property="product:price:currency" content="MXN">
        </head></html>"#
            .to_string(),
    )
}

async fn spawn_real_mode_server(mock_base: &str) -> (String, PathBuf, JoinHandle<()>) {
    let data_dir = std::env::temp_dir().join(format!("wybie_e2e_real_{}", Uuid::new_v4()));
    let config = AppConfig {
        host: "127.0.0.1".to_string(),
        port: 0,
        mock_mode: false,
        data_dir: data_dir.clone(),
        max_upload_bytes: DEFAULT_MAX_UPLOAD_BYTES,
        http_timeout_secs: DEFAULT_HTTP_TIMEOUT_SECS,
        frontend_origin: LAN_ALLOWED_ORIGINS.to_string(),
        gemini_api_key: None,
        gemini_model: DEFAULT_GEMINI_MODEL.to_string(),
        remove_bg_api_key: None,
        serper_api_key: None,
    };

    let remove_bg = RemoveBgClient::with_endpoint(
        "test-removebg-key".to_string(),
        format!("{mock_base}/removebg"),
        5,
    )
    .unwrap();
    let gemini = Arc::new(
        GeminiClient::with_base_url(
            "test-gemini-key".to_string(),
            DEFAULT_GEMINI_MODEL.to_string(),
            format!("{mock_base}/models"),
            5,
        )
        .unwrap(),
    );
    let serper = SerperClient::with_endpoints(
        "test-serper-key".to_string(),
        format!("{mock_base}/serper/shopping"),
        format!("{mock_base}/serper/search"),
        5,
    )
    .unwrap();
    let agents = AgentToolkit::with_tools(
        Arc::new(remove_bg),
        gemini.clone(),
        Arc::new(serper),
        gemini,
    );

    let state = AppState {
        store: JsonStore::new(&config.data_dir),
        auth: AuthStore::new(&config.data_dir),
        cache: DiskCache::new(&config.data_dir),
        jobs: JobManager::new(),
        agents,
        config,
    };

    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("debe enlazar puerto efímero");
    let addr = listener.local_addr().expect("debe obtener dirección local");
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (format!("http://{addr}"), data_dir, handle)
}

#[tokio::test]
async fn e2e_real_mode_with_mock_external_apis() {
    let (mock_base, mock_state, mock_handle) = spawn_mock_external_apis().await;
    let (base_url, data_dir, server_handle) = spawn_real_mode_server(&mock_base).await;
    let client = test_client();

    // 1. Health en modo real + clóset vacío inicial
    let health: Value = client
        .get(format!("{base_url}/api/health"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(health["status"], "ok");
    assert_eq!(health["mock_mode"], false);

    // 2. Subida #1 y subida #2 idéntica (verifica hit de caché bg_remove + vision_tag)
    let mut uploaded_ids = Vec::new();
    for _ in 0..2 {
        let form = multipart::Form::new().part(
            "file",
            multipart::Part::bytes(sample_png()).file_name("gabardina.png"),
        );
        let res = client
            .post(format!("{base_url}/api/garments/upload"))
            .multipart(form)
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::ACCEPTED);
        let accepted: JobAcceptedResponse = res.json().await.unwrap();
        let done = poll_job_completed(&client, &base_url, &accepted.job_id).await;
        let garment: Garment = serde_json::from_value(done.result.unwrap()).unwrap();
        assert_eq!(garment.name, "Gabardina técnica arena");
        assert_eq!(garment.category, GarmentCategory::Outerwear);
        assert!(garment.image_url.starts_with("/uploads/clean/"));
        assert!(garment.original_url.starts_with("/uploads/raw/"));
        let clean_res = client
            .get(format!("{base_url}{}", garment.image_url))
            .send()
            .await
            .unwrap();
        assert_eq!(clean_res.status(), StatusCode::OK);
        uploaded_ids.push(garment.id);
    }
    assert_ne!(uploaded_ids[0], uploaded_ids[1]);
    assert_eq!(mock_state.removebg_calls.load(Ordering::SeqCst), 1);
    assert_eq!(mock_state.gemini_tag_calls.load(Ordering::SeqCst), 1);

    // 3. Búsqueda por imagen (extract_search_query -> search_shopping) + hit de caché
    let search_png = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x09, 0x09];
    for _ in 0..2 {
        let form = multipart::Form::new().part(
            "file",
            multipart::Part::bytes(search_png.clone()).file_name("inspo-search.png"),
        );
        let res = client
            .post(format!("{base_url}/api/search"))
            .multipart(form)
            .send()
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::ACCEPTED);
        let accepted: JobAcceptedResponse = res.json().await.unwrap();
        let done = poll_job_completed(&client, &base_url, &accepted.job_id).await;
        let items: Vec<FoundItem> = serde_json::from_value(done.result.unwrap()).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].store, "Atelier Local");
    }
    assert_eq!(mock_state.gemini_query_calls.load(Ordering::SeqCst), 1);
    assert_eq!(mock_state.serper_shopping_calls.load(Ordering::SeqCst), 1);

    // 4. Búsqueda por link HTML OpenGraph
    let link_res = client
        .post(format!("{base_url}/api/search"))
        .json(&SearchRequest {
            mode: SearchMode::Link,
            query: format!("{mock_base}/product/gabardina"),
        })
        .send()
        .await
        .unwrap();
    assert_eq!(link_res.status(), StatusCode::ACCEPTED);
    let link_job: JobAcceptedResponse = link_res.json().await.unwrap();
    let link_done = poll_job_completed(&client, &base_url, &link_job.job_id).await;
    let link_items: Vec<FoundItem> = serde_json::from_value(link_done.result.unwrap()).unwrap();
    assert_eq!(link_items.len(), 1);
    assert_eq!(link_items[0].title, "Gabardina Impermeable Arena");
    assert_eq!(link_items[0].store, "Tienda Local");
    assert_eq!(link_items[0].price.as_deref(), Some("2190.00 MXN"));
    assert_eq!(
        link_items[0].image_url,
        format!("{mock_base}/assets/gabardina-og.jpg")
    );
    assert_eq!(mock_state.product_html_calls.load(Ordering::SeqCst), 1);

    // 5. Generación de outfits con imagen de referencia + sanitización de IDs
    let ref_form = multipart::Form::new().part(
        "file",
        multipart::Part::bytes(sample_png()).file_name("ref.png"),
    );
    let ref_res = client
        .post(format!("{base_url}/api/outfits/reference"))
        .multipart(ref_form)
        .send()
        .await
        .unwrap();
    assert_eq!(ref_res.status(), StatusCode::OK);
    let ref_body: ReferenceImageResponse = ref_res.json().await.unwrap();

    let gen_res = client
        .post(format!("{base_url}/api/outfits/generate"))
        .json(&OutfitRequest {
            anchor_garment_ids: vec![uploaded_ids[0].clone()],
            occasion: "entretiempo urbano".to_string(),
            season: Season::Otono,
            style: "minimalista".to_string(),
            reference_image_url: Some(ref_body.image_url),
        })
        .send()
        .await
        .unwrap();
    assert_eq!(gen_res.status(), StatusCode::ACCEPTED);
    let gen_job: JobAcceptedResponse = gen_res.json().await.unwrap();
    let gen_done = poll_job_completed(&client, &base_url, &gen_job.job_id).await;
    let proposals: Vec<OutfitProposal> = serde_json::from_value(gen_done.result.unwrap()).unwrap();
    assert_eq!(proposals.len(), 1);
    assert_eq!(proposals[0].garment_ids, uploaded_ids);
    assert_eq!(
        proposals[0].missing_piece_query.as_deref(),
        Some("botines piel negros")
    );
    assert_eq!(mock_state.gemini_stylist_calls.load(Ordering::SeqCst), 1);
    assert!(mock_state.stylist_saw_ref_image.load(Ordering::SeqCst));

    let saved_outfits: Vec<OutfitProposal> = client
        .get(format!("{base_url}/api/outfits"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(saved_outfits.len(), 1);

    mock_handle.abort();
    cleanup(data_dir, server_handle).await;
}
