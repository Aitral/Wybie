# Wybie — Roadmap de Ejecución Multiagente

> **Protocolo del Orquestador:**
> 1. Ejecuta las tareas estrictamente respetando la columna **Depende de**.
> 2. Las tareas dentro de una misma fase sin dependencias entre sí se despachan **en paralelo** a sub-agentes distintos.
> 3. Antes de avanzar a la siguiente tarea/fase, el Orquestador ejecuta el **Comando de verificación** y comprueba que pase con código de salida `0`.
> 4. Ningún sub-agente puede modificar archivos listados en **Archivos prohibidos** ni exceder las reglas de [`AGENTS.md`](../AGENTS.md) (`<200` líneas/archivo, `<30` líneas/función, cero `any`, cero secretos).
> 5. Todos los contratos deben coincidir 1:1 con [`docs/ARCHITECTURE.md`](./ARCHITECTURE.md).
> 6. Cada colaborador puede ejecutar los roles (Sub-agente 1, 2 y 3) mediante sus sub-agentes en la nube, directamente desde su sesión principal o mediante ejecutores locales opcionales (como OpenCode/Ollama) según lo disponible en su máquina.
---

## Fase 0 — Esqueleto y Contratos Congelados (Secuencial — Orquestador)

### `T0.1` — Inicializar Workspace, `.env.example` y `.gitignore`
- **Sub-agente:** Orquestador
- **Depende de:** Ninguna
- **Objetivo:** Crear `.env.example`, `.gitignore` (ignorando `backend/data/`, `backend/target/`, `frontend/node_modules/`, `frontend/dist/`, `.env`), `backend/Cargo.toml` con la lista mínima de crates de `ARCHITECTURE.md` y scaffold inicial de `frontend/` (Vite + React + TS estricto + Tailwind + `lucide-react`).
- **Archivos permitidos:** `.env.example`, `.gitignore`, `backend/Cargo.toml`, `frontend/package.json`, `frontend/tsconfig.json`, `frontend/vite.config.ts`, `frontend/index.html`, `frontend/src/index.css`, `frontend/src/main.tsx`.
- **Archivos prohibidos:** `backend/src/api/*`, `backend/src/agents/*`, `frontend/src/features/*`.
- **Criterio de aceptación:** Dependencias mínimas instaladas sin librerías extra; TypeScript con `"strict": true`.
- **Comando de verificación:**
  ```powershell
  cargo metadata --manifest-path backend/Cargo.toml --no-deps > $null; npm --prefix frontend run build
  ```

### `T0.2` — Congelar Contratos Compartidos (Rust + Traits + TypeScript)
- **Sub-agente:** Orquestador
- **Depende de:** `T0.1`
- **Objetivo:** Crear `backend/src/models/{mod,garment,job,search,outfit}.rs`, `backend/src/tools/mod.rs` (traits `BgRemover`, `VisionTagger`, `WebScout`, `StylistLlm` + `TaggedGarmentData`) y su espejo exacto `frontend/src/types/api.ts`, más un `backend/src/main.rs` mínimo temporal que declare los módulos para verificar compilación.
- **Archivos permitidos:** `backend/src/models/*`, `backend/src/tools/mod.rs`, `backend/src/main.rs`, `frontend/src/types/api.ts`.
- **Archivos prohibidos:** `backend/src/api/*`, `backend/src/storage/*`, `backend/src/jobs/*`, `backend/src/agents/*`, `frontend/src/features/*`.
- **Criterio de aceptación:** Todos los structs, enums, traits e interfaces coinciden exactamente con `docs/ARCHITECTURE.md`.
- **Comando de verificación:**
  ```powershell
  cargo check --manifest-path backend/Cargo.toml; npx --prefix frontend tsc --noEmit
  ```

---

## Fase 1 — Primer Flujo Vertical en `MOCK_MODE=true` (Día 1 — En Paralelo)

> **Meta de Fase 1:** Subir una foto desde la web → ver progreso por pasos del job → ver la prenda recortada y categorizada aparecer en el Clóset usando `MOCK_MODE=true`.

### `T1.1` — Configuración, Errores Controlados y Persistencia Local
- **Sub-agente:** Backend Core (Sub-agente 1)
- **Depende de:** `T0.2`
- **Objetivo:** Implementar `config.rs` (lectura de `.env` y constantes), `error.rs` (`AppError` con log `tracing::error!` y `ApiErrorResponse` seguro en español), `storage/json_store.rs` (lectura/escritura atómica de `closet.json` y `outfits.json` bajo `RwLock`) y `storage/files.rs` (validación MIME/magic bytes, tamaño máximo y guardado en `data/uploads/raw` y `clean`). Incluir pruebas unitarias pragmáticas para validación de archivos y `JsonStore`.
- **Archivos permitidos:** `backend/src/config.rs`, `backend/src/error.rs`, `backend/src/storage/*`.
- **Archivos prohibidos:** `backend/src/models/*`, `backend/src/agents/*`, `backend/src/tools/*`, `frontend/*`.
- **Criterio de aceptación:** Rechaza archivos vacíos, >8 MB o MIME no permitido con `400` en español; persiste y lee prendas sin corrupción.
- **Comando de verificación:**
  ```powershell
  cargo test --manifest-path backend/Cargo.toml storage
  ```

### `T1.2` — `MockTools`, Assets de Prueba y Esqueletos de los 3 Agentes
- **Sub-agente:** Agentes IA (Sub-agente 2)
- **Depende de:** `T0.2`
- **Objetivo:** Crear 4–6 PNGs transparentes ligeros en `backend/assets/mock/`, implementar `backend/src/tools/mock_tools.rs` cumpliendo los 4 traits de `tools/mod.rs` (con latencia simulada y salidas 100% en español) y crear `backend/src/agents/{mod,curator,scout,stylist}.rs` ejecutables con `MockTools` y actualizando pasos del job. Incluir pruebas unitarias de `MockTools` y del filtro de IDs válidos en `stylist.rs`.
- **Archivos permitidos:** `backend/src/tools/mock_tools.rs`, `backend/src/agents/*`, `backend/assets/mock/*`.
- **Archivos prohibidos:** `backend/src/models/*`, `backend/src/tools/mod.rs`, `backend/src/api/*`, `backend/src/storage/*`, `backend/src/jobs/*`, `frontend/*`.
- **Criterio de aceptación:** Los 3 agentes corren en `MOCK_MODE=true`, devuelven contratos válidos y `stylist.rs` usa únicamente IDs presentes en el clóset recibido.
- **Comando de verificación:**
  ```powershell
  cargo test --manifest-path backend/Cargo.toml mock
  ```

### `T1.3` — JobManager, Router Axum y Endpoints de Prendas + Jobs
- **Sub-agente:** Backend Core (Sub-agente 1)
- **Depende de:** `T1.1`, `T1.2`
- **Objetivo:** Implementar `jobs/manager.rs` (`Arc<RwLock<HashMap<String, JobState>>>`), `api/mod.rs` (Router, CORS, `ServeDir` para `/uploads` y `/assets/mock`, `GET /api/health`), `api/garments.rs` (`GET /api/garments`, `POST /api/garments/upload`, `PATCH /api/garments/:id` para renombrar prenda con validación en frontera, `DELETE /api/garments/:id`), `api/jobs.rs` (`GET /api/jobs/:id`) y cablear `main.rs` con `MOCK_MODE=true`.
- **Archivos permitidos:** `backend/src/jobs/manager.rs`, `backend/src/api/{mod,garments,jobs}.rs`, `backend/src/main.rs`.
- **Archivos prohibidos:** `backend/src/models/*`, `backend/src/agents/*`, `backend/src/tools/*`, `frontend/*`.
- **Criterio de aceptación:** `POST /api/garments/upload` devuelve `202` + `job_id`; `GET /api/jobs/:id` progresa hasta `completed` con un `Garment` guardado en `GET /api/garments`.
- **Comando de verificación:**
  ```powershell
  cargo check --manifest-path backend/Cargo.toml; cargo test --manifest-path backend/Cargo.toml
  ```

### `T1.4` — Design System Neo-Brutalismo, Servicios API y Shell Responsive
- **Sub-agente:** Frontend (Sub-agente 3)
- **Depende de:** `T0.2`
- **Objetivo:** Configurar fuentes (*Syne* / *Space Mono*) en `index.html`, tokens Neo-brutalistas en `index.css`, `constants.ts` (catálogos en español y constantes), `services/client.ts`, `services/jobs.ts` (helper de polling con manejo de errores seguros), primitivos en `components/ui/` (`BrutalButton`, `BrutalCard`, `BrutalTag`, `BrutalModal`) y `App.tsx` con navegación responsive (bottom bar móvil / top bar desktop de 4 pestañas).
- **Archivos permitidos:** `frontend/index.html`, `frontend/src/index.css`, `frontend/src/constants.ts`, `frontend/src/services/*`, `frontend/src/components/ui/*`, `frontend/src/App.tsx`.
- **Archivos prohibidos:** `frontend/src/types/api.ts`, `backend/*`.
- **Criterio de aceptación:** Sin `any`, componentes <200 líneas, navegación responsive sin chat operativa.
- **Comando de verificación:**
  ```powershell
  npx --prefix frontend tsc --noEmit; npm --prefix frontend run build
  ```

### `T1.5` — Vistas Clóset e Ingesta de Prenda (Conectadas a `MOCK_MODE`)
- **Sub-agente:** Frontend (Sub-agente 3)
- **Depende de:** `T1.4`
- **Objetivo:** Implementar `features/closet/` (grid de prendas recortadas, filtros por categoría y temporada, edición rápida del nombre vía `PATCH /api/garments/:id` y botón eliminar) y `features/upload/` (dropzone + cámara móvil `capture="environment"`, validación de tamaño/MIME en frontera, tarjeta de progreso por pasos del job y actualización automática del clóset).
- **Archivos permitidos:** `frontend/src/features/closet/*`, `frontend/src/features/upload/*`, `frontend/src/App.tsx`.
- **Archivos prohibidos:** `frontend/src/types/api.ts`, `backend/*`.
- **Criterio de aceptación:** Subir una imagen dispara el job, muestra los pasos en español y agrega la prenda al grid al completar.
- **Comando de verificación:**
  ```powershell
  npx --prefix frontend tsc --noEmit; npm --prefix frontend run build
  ```

---

## Fase 2 — Agentes Reales y MVP Completo (Día 2 — En Paralelo)

> **Meta de Fase 2:** Las 5 funciones obligatorias operando de punta a punta con `MOCK_MODE=false` (y fallback seguro a `MOCK_MODE=true`).

### `T2.1` — Endpoints de Búsqueda, Outfits, From-URL y Seed Inicial
- **Sub-agente:** Backend Core (Sub-agente 1)
- **Depende de:** `T1.3`
- **Objetivo:** Implementar `api/search.rs` (`POST /api/search` soportando JSON `text`/`link` y multipart `image`), `api/outfits.rs` (`POST /api/outfits/generate`, `POST /api/outfits/reference`, `GET /api/outfits`), `POST /api/garments/from-url` en `api/garments.rs`, validación estricta de URLs (`http`/`https`) y un seed opcional si `closet.json` no existe en `MOCK_MODE=true`.
- **Archivos permitidos:** `backend/src/api/*`, `backend/src/storage/*`.
- **Archivos prohibidos:** `backend/src/models/*`, `backend/src/agents/*`, `backend/src/tools/*`, `frontend/*`.
- **Criterio de aceptación:** Todos los endpoints del contrato en `ARCHITECTURE.md` registrados, validados y con tests unitarios de validación de URL/request.
- **Comando de verificación:**
  ```powershell
  cargo test --manifest-path backend/Cargo.toml
  ```

### `T2.2` — Clientes Reales `remove.bg` y `Gemini Flash` (Visión + Estilista)
- **Sub-agente:** Agentes IA (Sub-agente 2)
- **Depende de:** `T1.2`
- **Objetivo:** Implementar `backend/src/tools/remove_bg.rs` (multipart hacia `api.remove.bg`) y `backend/src/tools/gemini.rs` (`VisionTagger` para etiquetar prenda + extraer query de imagen, y `StylistLlm` para generar `OutfitProposal[]` en español usando `responseMimeType: "application/json"` y `responseSchema`). Conectar selección Mock vs Real en `agents/mod.rs`. Incluir pruebas unitarias de parseo de respuestas JSON válidas y malformadas (fallbacks controlados).
- **Archivos permitidos:** `backend/src/tools/remove_bg.rs`, `backend/src/tools/gemini.rs`, `backend/src/agents/*`.
- **Archivos prohibidos:** `backend/src/models/*`, `backend/src/tools/mod.rs`, `backend/src/api/*`, `backend/src/storage/*`, `frontend/*`.
- **Criterio de aceptación:** Cero secretos hardcodeados, timeouts configurables desde `config.rs`, errores de API mapeados a mensajes seguros en español y tests de parseo pasando.
- **Comando de verificación:**
  ```powershell
  cargo test --manifest-path backend/Cargo.toml gemini; cargo test --manifest-path backend/Cargo.toml remove_bg
  ```

### `T2.3` — Cliente Real `Serper.dev` y Extractor de Links (`scout.rs`)
- **Sub-agente:** Agentes IA (Sub-agente 2)
- **Depende de:** `T2.2`
- **Objetivo:** Implementar `backend/src/tools/serper.rs`: consulta a `google.serper.dev/shopping` (con fallback a `/search`) en español (`hl=es`, `gl=mx`) y extractor ligero de `og:title`/`og:image`/precio para URLs de tiendas usando librería estándar. Integrar flujo `image -> Gemini Vision query -> Serper.dev` en `agents/scout.rs`. Incluir pruebas unitarias de extracción de metadatos HTML y normalización de resultados Serper.
- **Archivos permitidos:** `backend/src/tools/serper.rs`, `backend/src/agents/scout.rs`, `backend/src/agents/mod.rs`.
- **Archivos prohibidos:** `backend/src/models/*`, `backend/src/tools/mod.rs`, `backend/src/api/*`, `frontend/*`.
- **Criterio de aceptación:** Los 3 modos de búsqueda (`link`, `text`, `image`) devuelven `FoundItem[]` limpios y válidos; errores HTTP se reportan de forma segura.
- **Comando de verificación:**
  ```powershell
  cargo test --manifest-path backend/Cargo.toml serper
  ```

### `T2.4` — Vista Buscador / Scout (3 Modos + Guardar al Clóset)
- **Sub-agente:** Frontend (Sub-agente 3)
- **Depende de:** `T1.4`
- **Objetivo:** Implementar `features/scout/` con pestañas `LINK` | `TEXTO` | `IMAGEN`, progreso del job en vivo, grid editorial de `FoundItem` con botones `ABRIR TIENDA` (target `_blank` `rel="noopener noreferrer"`) y `+ GUARDAR AL CLÓSET` (llama a `POST /api/garments/from-url` y sigue su job). Soportar query prellenada al llegar desde el Estudio de Outfits.
- **Archivos permitidos:** `frontend/src/features/scout/*`, `frontend/src/App.tsx`.
- **Archivos prohibidos:** `frontend/src/types/api.ts`, `backend/*`.
- **Criterio de aceptación:** Los 3 modos funcionan en móvil y desktop, con estados vacíos y errores seguros en español.
- **Comando de verificación:**
  ```powershell
  npx --prefix frontend tsc --noEmit; npm --prefix frontend run build
  ```

### `T2.5` — Vista Estudio de Outfits (Controles + Lookbook Editorial)
- **Sub-agente:** Frontend (Sub-agente 3)
- **Depende de:** `T1.5`, `T2.4`
- **Objetivo:** Implementar `features/outfits/` con controles sin chat: selector de origen (`Mi Clóset` / `Foto de Referencia`), chips de ocasión y temporada, selector visual de 1–2 prendas ancla, botón `GENERAR LOOKBOOK` y tarjetas editoriales de `OutfitProposal` mostrando las imágenes recortadas de `garment_ids`, paleta de colores, nota editorial y botón `BUSCAR ESTA PIEZA` que navega al Scout con `missing_piece_query`.
- **Archivos permitidos:** `frontend/src/features/outfits/*`, `frontend/src/App.tsx`.
- **Archivos prohibidos:** `frontend/src/types/api.ts`, `backend/*`.
- **Criterio de aceptación:** Flujo completo de generación y visualización de Lookbook; navegación directa al Scout si existe `missing_piece_query`.
- **Comando de verificación:**
  ```powershell
  npx --prefix frontend tsc --noEmit; npm --prefix frontend run build
  ```

---

## Fase 3 — Estabilidad de Demo, Pulido y Opcionales (Día 3)

### `T3.1` — Caché en Disco, Endurecimiento y Prueba en Red Local
- **Sub-agente:** Backend Core (Sub-agente 1)
- **Depende de:** `T2.1`, `T2.3`
- **Objetivo:** Agregar caché simple en `backend/data/cache/` por hash de imagen/query para proteger créditos de `remove.bg` y `Serper.dev` en la demo, verificar timeouts, CORS para acceso desde celular en red local y eliminar cualquier warning o código muerto.
- **Archivos permitidos:** `backend/src/storage/*`, `backend/src/api/*`, `backend/src/config.rs`.
- **Archivos prohibidos:** `backend/src/models/*`, `frontend/*`.
- **Criterio de aceptación:** Compila con 0 warnings (`cargo clippy` / `cargo test`), llamadas repetidas reutilizan caché local.
- **Comando de verificación:**
  ```powershell
  cargo test --manifest-path backend/Cargo.toml; cargo clippy --manifest-path backend/Cargo.toml -- -D warnings
  ```

### `T3.2` — Calibración de Prompts en Español y Manejo de Rate-Limits
- **Sub-agente:** Agentes IA (Sub-agente 2)
- **Depende de:** `T2.3`
- **Objetivo:** Afinar prompts de `gemini.rs` para mejorar calidad de combinaciones, concisión de notas editoriales en español y precisión de queries de búsqueda visual; agregar 1 reintento suave ante HTTP `429`/`503` y verificar 0 warnings.
- **Archivos permitidos:** `backend/src/agents/*`, `backend/src/tools/{gemini,remove_bg,serper}.rs`.
- **Archivos prohibidos:** `backend/src/models/*`, `backend/src/tools/mod.rs`, `backend/src/api/*`, `frontend/*`.
- **Criterio de aceptación:** Prompts limpios, reintento controlado sin bucles infinitos y suite de tests en verde.
- **Comando de verificación:**
  ```powershell
  cargo test --manifest-path backend/Cargo.toml; cargo clippy --manifest-path backend/Cargo.toml -- -D warnings
  ```

### `T3.3` — Pulido Neo-Brutalismo, QA Responsive y Build de Producción
- **Sub-agente:** Frontend (Sub-agente 3)
- **Depende de:** `T2.5`
- **Objetivo:** Pulir contraste, jerarquía tipográfica, estados vacíos/carga y fluidez táctil en pantallas móviles (`375px`–`430px`) y desktop (`1280px+`). Eliminar cualquier `console.log`, import sin usar o warning de TypeScript.
- **Archivos permitidos:** `frontend/src/*` (excepto `types/api.ts`).
- **Archivos prohibidos:** `frontend/src/types/api.ts`, `backend/*`.
- **Criterio de aceptación:** Build limpio sin errores ni warnings; todas las vistas usables en móvil sin desbordamiento horizontal.
- **Comando de verificación:**
  ```powershell
  npx --prefix frontend tsc --noEmit; npm --prefix frontend run build
  ```

### `T3.4` — *(OPCIONAL — Solo si el MVP está 100% estable antes del mediodía del Día 3)*
- **Sub-agente:** Orquestador (autoriza cambio de contrato) → Backend Core + Frontend
- **Depende de:** `T3.1`, `T3.2`, `T3.3`
- **Objetivo:**
  1. Edición manual rápida de categoría y colores en ficha de prenda (ampliando `PATCH /api/garments/:id`).
  2. Visor de maniquí 3D paramétrico básico (sliders de altura, hombros, cintura y cadera) en `frontend/src/features/mannequin/` agregando `three`, `@react-three/fiber` y `@react-three/drei` solo si se aprueba esta tarea.
- **Archivos permitidos:** `backend/src/api/garments.rs`, `frontend/src/features/closet/*`, `frontend/src/features/mannequin/*`.
- **Archivos prohibidos:** `backend/src/agents/*`, `backend/src/tools/*`.
- **Criterio de aceptación:** No rompe ninguna función del MVP; el visor 3D carga de forma aislada (lazy) sin degradar móvil.
- **Comando de verificación:**
  ```powershell
  cargo test --manifest-path backend/Cargo.toml; npx --prefix frontend tsc --noEmit; npm --prefix frontend run build
  ```
