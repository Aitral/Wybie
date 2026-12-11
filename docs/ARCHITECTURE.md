# Wybie — Arquitectura y Contratos (Fuente Única de Verdad)

> **Propósito:** Este documento es la Fuente Única de Verdad (SSOT) para el **Orquestador** y los **Sub-agentes IA**. Ningún sub-agente puede inventar campos, rutas, tipos o dependencias fuera de este contrato sin aprobación del Orquestador. Toda implementación debe respetar estrictamente [`AGENTS.md`](../AGENTS.md).

---

## 1. Decisiones Técnicas Cerradas

| Área | Decisión |
| :--- | :--- |
| **Producto** | Clóset Virtual Multiagente web responsive (**cero chat**; orientado a acciones y resultados terminados). |
| **Idioma** | **100% en español** (UI, etiquetas visibles, pasos de jobs, notas editoriales y errores seguros). |
| **Stack Backend** | Rust: `axum` (`multipart`), `tokio` (`rt-multi-thread`, `macros`), `serde`, `serde_json`, `reqwest` (`json`, `multipart`), `tower-http` (`cors`, `fs`), `uuid` (`v4`, `serde`), `dotenvy`, `tracing`, `tracing-subscriber`. |
| **Stack Frontend** | React + TypeScript estricto (`strict: true`, cero `any`) + Vite + Tailwind CSS (`@tailwindcss/vite`) + `lucide-react`. |
| **Proveedores IA** | **VLM + Estilista:** Google Gemini API (modelo Flash, salida JSON estructurada) vía `reqwest`. **Fondo:** `remove.bg` API (plan gratuito). **Búsqueda:** `Serper.dev` (Google Shopping/Search; búsqueda por imagen = `Gemini Vision -> query -> Serper.dev`). |
| **Persistencia y Auth** | Disco local (`backend/data/closet.json`, `backend/data/outfits.json`, `backend/data/uploads/`). **Sin login ni autenticación.** |
| **Modo Simulado** | `MOCK_MODE=true` por defecto en desarrollo para avanzar desde el Día 1 sin API keys ni consumo de créditos. |
| **Reglas de Código** | Archivos `<200` líneas, funciones `<30` líneas, flujo plano (máx. 2 niveles `if/else`, early returns), cero valores mágicos, validación en frontera, fallos controlados y cero secretos en código. |

---

## 2. Estructura de Carpetas y Matriz de Propiedad por Sub-agente

```text
Wybie/
├── AGENTS.md
├── .env.example
├── docs/
│   ├── ARCHITECTURE.md
│   └── ROADMAP.md
├── backend/
│   ├── Cargo.toml
│   ├── data/                        # Ignorado en Git (uploads/raw/, uploads/clean/, closet.json, outfits.json, cache/)
│   ├── assets/mock/                 # PNGs transparentes de prueba para MOCK_MODE
│   └── src/
│       ├── main.rs                  # Bootstrap del servidor (<80 líneas)
│       ├── config.rs                # Variables de entorno y constantes globales
│       ├── error.rs                 # AppError -> log interno + JSON seguro en español
│       ├── models/                  # CONGELADO POR ORQUESTADOR (Fase 0)
│       │   ├── mod.rs
│       │   ├── garment.rs
│       │   ├── job.rs
│       │   ├── search.rs
│       │   └── outfit.rs
│       ├── api/                     # Sub-agente 1: Backend Core
│       │   ├── mod.rs               # Router, CORS, ServeDir y AppState
│       │   ├── garments.rs
│       │   ├── search.rs
│       │   ├── outfits.rs
│       │   └── jobs.rs
│       ├── storage/                 # Sub-agente 1: Backend Core
│       │   ├── mod.rs
│       │   ├── json_store.rs
│       │   └── files.rs
│       ├── jobs/                    # Sub-agente 1: Backend Core
│       │   └── manager.rs
│       ├── agents/                  # Sub-agente 2: Agentes IA
│       │   ├── mod.rs
│       │   ├── curator.rs
│       │   ├── scout.rs
│       │   └── stylist.rs
│       └── tools/                   # Sub-agente 2: Agentes IA (traits congelados en Fase 0)
│           ├── mod.rs               # CONGELADO POR ORQUESTADOR (traits)
│           ├── mock_tools.rs
│           ├── remove_bg.rs
│           ├── gemini.rs
│           └── serper.rs
└── frontend/                        # Sub-agente 3: Frontend
    ├── package.json
    ├── tsconfig.json
    ├── vite.config.ts
    ├── index.html
    └── src/
        ├── main.tsx
        ├── App.tsx
        ├── index.css
        ├── constants.ts
        ├── types/
        │   └── api.ts               # CONGELADO POR ORQUESTADOR (Fase 0)
        ├── services/
        │   ├── client.ts
        │   └── jobs.ts
        ├── components/ui/
        └── features/
            ├── closet/
            ├── upload/
            ├── scout/
            ├── outfits/
            └── mannequin/           # Opcional (solo Fase 3 si sobra tiempo)
```

### Matriz de Propiedad (Anti-conflictos)

| Rol | Rutas PERMITIDAS | Rutas PROHIBIDAS |
| :--- | :--- | :--- |
| **Orquestador** | `.env.example`, `.gitignore`, `backend/Cargo.toml`, `backend/src/models/*`, `backend/src/tools/mod.rs`, `frontend/package.json`, `frontend/src/types/api.ts`, `docs/*` | Implementación interna de handlers, agentes o componentes UI (salvo integración final). |
| **Sub-agente 1: Backend Core** | `backend/src/main.rs`, `config.rs`, `error.rs`, `api/*`, `storage/*`, `jobs/*` | `backend/src/models/*`, `backend/src/agents/*`, `backend/src/tools/*`, `frontend/*` |
| **Sub-agente 2: Agentes IA** | `backend/src/agents/*`, `backend/src/tools/mock_tools.rs`, `remove_bg.rs`, `gemini.rs`, `serper.rs`, `backend/assets/mock/*` | `backend/src/models/*`, `backend/src/tools/mod.rs`, `backend/src/api/*`, `storage/*`, `jobs/*`, `frontend/*` |
| **Sub-agente 3: Frontend** | `frontend/index.html`, `frontend/src/*` (excepto `types/api.ts`) | `frontend/src/types/api.ts`, `backend/*` |

> Si un sub-agente detecta que falta un campo en un contrato o una dependencia en `Cargo.toml`/`package.json`, **debe detenerse y reportarlo al Orquestador**, nunca modificarlo unilateralmente.

---

## 3. Contratos Exactos de Datos (Rust ↔ TypeScript)

### 3.1 `backend/src/models/garment.rs`

```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GarmentCategory {
    Top,
    Bottom,
    Outerwear,
    Shoes,
    Dress,
    Accessory,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Season {
    Primavera,
    Verano,
    Otono,
    Invierno,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Garment {
    pub id: String,
    pub name: String,
    pub image_url: String,
    pub original_url: String,
    pub category: GarmentCategory,
    pub colors: Vec<String>,
    pub style_tags: Vec<String>,
    pub seasons: Vec<Season>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateGarmentFromUrlRequest {
    pub image_url: String,
    pub title_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateGarmentRequest {
    pub name: String,
}
```

### 3.2 `backend/src/models/job.rs`

```rust
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Queued,
    Processing,
    Completed,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobAcceptedResponse {
    pub job_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobState {
    pub id: String,
    pub status: JobStatus,
    pub step: String,
    pub progress: u8,
    pub result: Option<Value>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiErrorResponse {
    pub error: String,
}
```

### 3.3 `backend/src/models/search.rs`

```rust
use serde::{Deserialize, Serialize};
use crate::models::garment::GarmentCategory;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SearchMode {
    Text,
    Link,
    Image,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchRequest {
    pub mode: SearchMode,
    pub query: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FoundItem {
    pub title: String,
    pub store: String,
    pub price: Option<String>,
    pub image_url: String,
    pub product_url: String,
    pub category_hint: Option<GarmentCategory>,
}
```

### 3.4 `backend/src/models/outfit.rs`

```rust
use serde::{Deserialize, Serialize};
use crate::models::garment::Season;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutfitRequest {
    pub anchor_garment_ids: Vec<String>,
    pub occasion: String,
    pub season: Season,
    pub style: String,
    pub reference_image_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutfitProposal {
    pub id: String,
    pub title: String,
    pub garment_ids: Vec<String>,
    pub editorial_note: String,
    pub palette: Vec<String>,
    pub missing_piece_query: Option<String>,
}
```

### 3.5 Espejo Exacto en TypeScript (`frontend/src/types/api.ts`)

```ts
export type GarmentCategory =
  | "top"
  | "bottom"
  | "outerwear"
  | "shoes"
  | "dress"
  | "accessory";

export type Season = "primavera" | "verano" | "otono" | "invierno";

export interface Garment {
  id: string;
  name: string;
  image_url: string;
  original_url: string;
  category: GarmentCategory;
  colors: string[];
  style_tags: string[];
  seasons: Season[];
}

export interface CreateGarmentFromUrlRequest {
  image_url: string;
  title_hint?: string | null;
}

export interface UpdateGarmentRequest {
  name: string;
}

export type JobStatus = "queued" | "processing" | "completed" | "failed";

export interface JobAcceptedResponse {
  job_id: string;
}

export interface JobState<T = unknown> {
  id: string;
  status: JobStatus;
  step: string;
  progress: number;
  result: T | null;
  error: string | null;
}

export interface ApiErrorResponse {
  error: string;
}

export type SearchMode = "text" | "link" | "image";

export interface SearchRequest {
  mode: SearchMode;
  query: string;
}

export interface FoundItem {
  title: string;
  store: string;
  price: string | null;
  image_url: string;
  product_url: string;
  category_hint: GarmentCategory | null;
}

export interface OutfitRequest {
  anchor_garment_ids: string[];
  occasion: string;
  season: Season;
  style: string;
  reference_image_url?: string | null;
}

export interface OutfitProposal {
  id: string;
  title: string;
  garment_ids: string[];
  editorial_note: string;
  palette: string[];
  missing_piece_query: string | null;
}
```

---

## 4. Contrato de Endpoints REST

Base URL local: `http://localhost:8080` (configurable vía `VITE_API_BASE_URL`).

| Método y Ruta | Entrada | Código y Respuesta Exitosa | Errores Esperados (`ApiErrorResponse`) |
| :--- | :--- | :--- | :--- |
| `GET /api/health` | — | `200` `{"status":"ok","mock_mode":true}` | — |
| `GET /api/garments` | — | `200` `Garment[]` | `500` |
| `POST /api/garments/upload` | `multipart/form-data` campo `file` (`image/jpeg`, `image/png`, `image/webp`, máx. `8 MB`) | `202` `JobAcceptedResponse` → al terminar `job.result` = `Garment` | `400` archivo inválido/vacío/grande |
| `POST /api/garments/from-url` | JSON `CreateGarmentFromUrlRequest` | `202` `JobAcceptedResponse` → `job.result` = `Garment` | `400` URL inválida |
| `PATCH /api/garments/:id` | Path `id` + JSON `UpdateGarmentRequest` (`name` no vacío, máx. `80` chars) | `200` `Garment` | `400` nombre vacío o largo, `404` prenda no encontrada |
| `DELETE /api/garments/:id` | Path `id` | `204` sin cuerpo | `404` prenda no encontrada |
| `POST /api/search` | JSON `SearchRequest` (`mode`: `"text"` \| `"link"`) **o** `multipart/form-data` con campo `file` (para búsqueda por imagen) | `202` `JobAcceptedResponse` → `job.result` = `FoundItem[]` | `400` query vacía o imagen inválida |
| `POST /api/outfits/generate` | JSON `OutfitRequest` (si hay imagen de referencia, se sube primero con `POST /api/outfits/reference` o `multipart`) | `202` `JobAcceptedResponse` → `job.result` = `OutfitProposal[]` | `400` clóset vacío o parámetros inválidos |
| `POST /api/outfits/reference` | `multipart/form-data` campo `file` | `200` `{"image_url":"/uploads/raw/..."}` | `400` imagen inválida |
| `GET /api/outfits` | — | `200` `OutfitProposal[]` | `500` |
| `GET /api/jobs/:id` | Path `id` | `200` `JobState` | `404` trabajo no encontrado |
| `GET /uploads/*` | Estático | `200` imagen raw o PNG limpio | `404` |
| `GET /assets/mock/*` | Estático | `200` PNG de prueba | `404` |

---

## 5. Contratos de Traits y Arquitectura Multiagente (`backend/src/tools/mod.rs`)

Para desacoplar `Backend Core` y `Agentes IA`, todas las herramientas implementan traits async (usando `Pin<Box<dyn Future<...> + Send>>` de la librería estándar — sin agregar `async-trait` como dependencia extra):

```rust
pub struct TaggedGarmentData {
    pub name: String,
    pub category: GarmentCategory,
    pub colors: Vec<String>,
    pub style_tags: Vec<String>,
    pub seasons: Vec<Season>,
}
```

Traits congelados en `backend/src/tools/mod.rs`:
1. **`BgRemover`**: `remove_background(&self, image_bytes: Vec<u8>, filename: String) -> ToolFuture<Vec<u8>>` (devuelve bytes PNG transparente).
2. **`VisionTagger`**:
   - `tag_garment(&self, image_bytes: Vec<u8>, mime_type: String) -> ToolFuture<TaggedGarmentData>`
   - `extract_search_query(&self, image_bytes: Vec<u8>, mime_type: String) -> ToolFuture<String>`
3. **`WebScout`**:
   - `search_shopping(&self, query: String) -> ToolFuture<Vec<FoundItem>>`
   - `extract_from_link(&self, url: String) -> ToolFuture<FoundItem>`
4. **`StylistLlm`**:
   - `generate_outfits(&self, closet: Vec<Garment>, request: OutfitRequest, reference_bytes: Option<(Vec<u8>, String)>) -> ToolFuture<Vec<OutfitProposal>>`

### Flujo de los 3 Agentes (`backend/src/agents/`)
1. **`curator.rs` (`run_curator`)**:
   - Paso 1 (`25%`): `"Quitando fondo de la prenda..."` → `BgRemover::remove_background` → guarda PNG en `data/uploads/clean/<id>.png`.
   - Paso 2 (`70%`): `"Clasificando categoría y estilo..."` → `VisionTagger::tag_garment`.
   - Paso 3 (`100%`): Guarda `Garment` en `JsonStore` y completa `JobState` con `Garment`.
2. **`scout.rs` (`run_scout`)**:
   - Modo `link`: `"Analizando enlace de tienda..."` → `WebScout::extract_from_link` → devuelve `[FoundItem]`.
   - Modo `text`: `"Buscando prendas en tiendas..."` → `WebScout::search_shopping`.
   - Modo `image`: `"Analizando imagen de referencia..."` (`35%`) → `VisionTagger::extract_search_query` → `"Buscando prendas similares..."` (`75%`) → `WebScout::search_shopping`.
3. **`stylist.rs` (`run_stylist`)**:
   - Valida que el clóset tenga al menos 2 prendas (si no, error controlado en español).
   - Paso 1 (`40%`): `"Analizando tu clóset y ocasión..."` → `StylistLlm::generate_outfits`.
   - Paso 2 (`90%`): Filtra cualquier `garment_id` alucinado que no exista en `closet.json`.
   - Paso 3 (`100%`): Persiste en `outfits.json` y completa `JobState` con `OutfitProposal[]`.

### Detalles de Proveedores Reales (`MOCK_MODE=false`)
- **Gemini Flash (`gemini.rs`):** Endpoint REST `https://generativelanguage.googleapis.com/v1beta/models/{GEMINI_MODEL}:generateContent` con `generationConfig.responseMimeType = "application/json"` y `responseSchema` estricto. Prompt siempre en español exigiendo etiquetas, nombres y notas editoriales en español.
- **remove.bg (`remove_bg.rs`):** `POST https://api.remove.bg/v1.0/removebg` con header `X-Api-Key: {REMOVE_BG_API_KEY}`, multipart `image_file` y `size=auto`. Si se agotan créditos o falla la API, devuelve error controlado en español (y opcionalmente registra warning).
- **Serper.dev (`serper.rs`):** `POST https://google.serper.dev/shopping` (fallback `/search`) con header `X-API-KEY: {SERPER_API_KEY}`, payload `{"q": query, "gl": "mx", "hl": "es", "num": 8}`. Para `extract_from_link`, hace `GET` con timeout corto y extrae `og:title`, `og:image`, dominio y precio con utilidades estándar de Rust (sin dependencias extra).

---

## 6. Configuración y Constantes (Cero Valores Mágicos)

### `.env.example`
```env
HOST=0.0.0.0
PORT=8080
MOCK_MODE=true
DATA_DIR=./data
MAX_UPLOAD_BYTES=8388608
HTTP_TIMEOUT_SECS=25
FRONTEND_ORIGIN=http://localhost:5173

# Requeridas solo cuando MOCK_MODE=false
GEMINI_API_KEY=
GEMINI_MODEL=gemini-2.5-flash
REMOVE_BG_API_KEY=
SERPER_API_KEY=
```

### Constantes Frontend (`frontend/src/constants.ts`)
- `API_BASE_URL` (desde `import.meta.env.VITE_API_BASE_URL ?? "http://localhost:8080"`)
- `JOB_POLL_INTERVAL_MS = 1000`
- `MAX_UPLOAD_BYTES = 8 * 1024 * 1024`
- `ALLOWED_IMAGE_TYPES = ["image/jpeg", "image/png", "image/webp"]`
- Mapas de etiquetas en español para `GarmentCategory` (`top -> "Tops"`, `bottom -> "Inferiores"`, `outerwear -> "Abrigos"`, `shoes -> "Calzado"`, `dress -> "Vestidos"`, `accessory -> "Accesorios"`) y `Season` (`primavera`, `verano`, `otono -> "Otoño"`, `invierno`).

---

## 7. Guía Visual Neo-Brutalismo Editorial (Sub-agente 3)

- **Paleta (Galería Blanca + Azul Klein):** Fondo blanco puro `#FFFFFF`, tinta `#0A0A0A`, superficie tarjeta `#F7F7F5`, superficie secundaria `#ECECE8`, acento primario Azul Klein `#0047AB` (texto `#FFFFFF`), alerta/eliminar `#C92A2A`, texto secundario `#555552`. Sin neón ni violeta/lavanda.
- **Tipografía:** Display (*Syne* / *Archivo Black*) para encabezados editoriales + Monospace (*Space Mono*) para categorías, tags, precios y pasos de agentes.
- **Primitivos:** Bordes `2px solid #0A0A0A`, `rounded-none`, sombras duras `4px 4px 0 #0A0A0A`, hover limpio (`-2px` en tarjetas, sin tilt), efecto presión `active:translate-x-[2px] active:translate-y-[2px] active:shadow-none`.
- **Responsive:** Barra inferior fija (4 pestañas) en móvil (`< md`); barra superior editorial en desktop (`>= md`).
- **4 Vistas (cero chat):** `Clóset` (incluye edición rápida del nombre de prenda), `Ingesta (Modal/Drawer)`, `Buscador (Link | Texto | Imagen)`, `Estudio de Outfits (Lookbook)`.
