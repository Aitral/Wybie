import assert from "node:assert/strict";
import { afterEach, describe, it } from "node:test";
import {
  API_BASE_URL,
  MAX_UPLOAD_BYTES,
  validateGarmentName,
  validateImageMeta,
} from "../src/constants.ts";
import {
  checkHealth,
  deleteGarmentApi,
  fetchGarments,
  generateOutfitsApi,
  importGarmentFromUrl,
  renameGarment,
  resolveAssetUrl,
  searchGarmentsTextOrLink,
} from "../src/services/client.ts";
import { buildDemoOutfits, DEMO_INITIAL_GARMENTS } from "../src/services/demoData.ts";
import { pollJob } from "../src/services/jobs.ts";
import type {
  Garment,
  JobState,
  JobStatus,
  OutfitRequest,
} from "../src/types/api.ts";

interface RecordedCall {
  url: string;
  init: RequestInit | undefined;
}

const originalFetch = globalThis.fetch;

afterEach(() => {
  globalThis.fetch = originalFetch;
});

function jsonResponse(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "Content-Type": "application/json" },
  });
}

function mockFetch(
  handler: (url: string, init: RequestInit | undefined) => Promise<Response> | Response,
): RecordedCall[] {
  const calls: RecordedCall[] = [];
  globalThis.fetch = async (
    input: RequestInfo | URL,
    init?: RequestInit,
  ): Promise<Response> => {
    const url =
      typeof input === "string"
        ? input
        : input instanceof URL
          ? input.toString()
          : input.url;
    calls.push({ url, init });
    return handler(url, init);
  };
  return calls;
}

function makeGarment(overrides: Partial<Garment> = {}): Garment {
  return {
    id: "g_1",
    name: "Gabardina beige",
    image_url: "/uploads/clean/g_1.png",
    original_url: "/uploads/raw/g_1.jpg",
    category: "outerwear",
    colors: ["beige"],
    style_tags: ["editorial"],
    seasons: ["otono"],
    ...overrides,
  };
}

describe("resolveAssetUrl", () => {
  it("preserva URLs absolutas, esquemas demo:// y resuelve rutas relativas", () => {
    assert.equal(
      resolveAssetUrl("https://cdn.wybie.example/a.png"),
      "https://cdn.wybie.example/a.png",
    );
    assert.equal(
      resolveAssetUrl("http://cdn.wybie.example/b.jpg"),
      "http://cdn.wybie.example/b.jpg",
    );
    assert.equal(resolveAssetUrl("demo://outerwear"), "demo://outerwear");
    assert.equal(
      resolveAssetUrl("/uploads/clean/g_1.png"),
      `${API_BASE_URL}/uploads/clean/g_1.png`,
    );
  });
});

describe("checkHealth", () => {
  it("retorna el estado cuando responde 200", async () => {
    const calls = mockFetch(() => jsonResponse({ status: "ok", mock_mode: true }, 200));

    const result = await checkHealth();

    assert.deepEqual(result, { status: "ok", mock_mode: true });
    assert.equal(calls[0]?.url, `${API_BASE_URL}/api/health`);
  });

  it("retorna null en respuesta 500", async () => {
    mockFetch(() => jsonResponse({ error: "Fallo interno" }, 500));
    assert.equal(await checkHealth(), null);
  });

  it("retorna null cuando fetch lanza error de red", async () => {
    mockFetch(() => {
      throw new Error("Failed to fetch");
    });
    assert.equal(await checkHealth(), null);
  });
});

describe("API de prendas", () => {
  it("fetchGarments retorna la lista de prendas", async () => {
    const sample = [makeGarment()];
    const calls = mockFetch(() => jsonResponse(sample, 200));

    const garments = await fetchGarments();

    assert.deepEqual(garments, sample);
    assert.equal(calls[0]?.url, `${API_BASE_URL}/api/garments`);
  });

  it("renameGarment envía PATCH /api/garments/g_1 con { name } y propaga error 400", async () => {
    const updated = makeGarment({ name: "Trench técnico" });
    const calls = mockFetch(() => jsonResponse(updated, 200));

    const result = await renameGarment("g_1", { name: "Trench técnico" });

    assert.deepEqual(result, updated);
    assert.equal(calls[0]?.url, `${API_BASE_URL}/api/garments/g_1`);
    assert.equal(calls[0]?.init?.method, "PATCH");
    assert.deepEqual(JSON.parse(String(calls[0]?.init?.body)), {
      name: "Trench técnico",
    });

    mockFetch(() => jsonResponse({ error: "El nombre no puede estar vacío." }, 400));
    await assert.rejects(
      () => renameGarment("g_1", { name: "   " }),
      { message: "El nombre no puede estar vacío." },
    );
  });

  it("deleteGarmentApi maneja 204, 404 en español y fallo de red controlado", async () => {
    const calls = mockFetch(() => new Response(null, { status: 204 }));
    await assert.doesNotReject(() => deleteGarmentApi("g_1"));
    assert.equal(calls[0]?.url, `${API_BASE_URL}/api/garments/g_1`);
    assert.equal(calls[0]?.init?.method, "DELETE");

    mockFetch(() => jsonResponse({ error: "Prenda no encontrada." }, 404));
    await assert.rejects(
      () => deleteGarmentApi("g_404"),
      { message: "Prenda no encontrada." },
    );

    mockFetch(() => {
      throw new TypeError("Failed to fetch");
    });
    await assert.rejects(
      () => deleteGarmentApi("g_1"),
      { message: "No se pudo conectar con el servidor de Wybie." },
    );
  });
});

describe("Jobs de ingesta, búsqueda y outfits", () => {
  it("importGarmentFromUrl envía image_url y title_hint a POST /api/garments/from-url", async () => {
    const calls = mockFetch(() => jsonResponse({ job_id: "job_url_1" }, 202));

    const res = await importGarmentFromUrl({
      image_url: "https://tienda.example/abrigo.jpg",
      title_hint: "Abrigo lana",
    });

    assert.deepEqual(res, { job_id: "job_url_1" });
    assert.equal(calls[0]?.url, `${API_BASE_URL}/api/garments/from-url`);
    assert.equal(calls[0]?.init?.method, "POST");
    assert.deepEqual(JSON.parse(String(calls[0]?.init?.body)), {
      image_url: "https://tienda.example/abrigo.jpg",
      title_hint: "Abrigo lana",
    });
  });

  it("searchGarmentsTextOrLink envía POST /api/search", async () => {
    const calls = mockFetch(() => jsonResponse({ job_id: "job_search_1" }, 202));

    const res = await searchGarmentsTextOrLink({
      mode: "text",
      query: "mocasines negros",
    });

    assert.deepEqual(res, { job_id: "job_search_1" });
    assert.equal(calls[0]?.url, `${API_BASE_URL}/api/search`);
    assert.equal(calls[0]?.init?.method, "POST");
  });

  it("generateOutfitsApi envía POST /api/outfits/generate", async () => {
    const calls = mockFetch(() => jsonResponse({ job_id: "job_out_1" }, 202));
    const payload: OutfitRequest = {
      anchor_garment_ids: ["g_01"],
      occasion: "Oficina creativa",
      season: "otono",
      style: "Editorial",
    };

    const res = await generateOutfitsApi(payload);

    assert.deepEqual(res, { job_id: "job_out_1" });
    assert.equal(calls[0]?.url, `${API_BASE_URL}/api/outfits/generate`);
    assert.equal(calls[0]?.init?.method, "POST");
    assert.deepEqual(JSON.parse(String(calls[0]?.init?.body)), payload);
  });
});

describe("pollJob", () => {
  it("recorre queued -> processing -> completed invocando onUpdate y retorna result", async () => {
    const expected = makeGarment({ id: "g_new" });
    const states: JobState<Garment>[] = [
      { id: "j_1", status: "queued", step: "En cola", progress: 10, result: null, error: null },
      { id: "j_1", status: "processing", step: "Etiquetando", progress: 65, result: null, error: null },
      { id: "j_1", status: "completed", step: "Listo", progress: 100, result: expected, error: null },
    ];
    let stepIndex = 0;
    mockFetch(() => {
      const next = states[stepIndex];
      stepIndex += 1;
      return jsonResponse(next, 200);
    });

    const seenStatuses: JobStatus[] = [];
    const result = await pollJob<Garment>(
      "j_1",
      (state) => seenStatuses.push(state.status),
      1,
    );

    assert.deepEqual(seenStatuses, ["queued", "processing", "completed"]);
    assert.deepEqual(result, expected);
  });

  it("lanza Error con state.error cuando el job termina en failed", async () => {
    mockFetch(() =>
      jsonResponse(
        {
          id: "j_fail",
          status: "failed",
          step: "Error",
          progress: 0,
          result: null,
          error: "La imagen no es legible.",
        } satisfies JobState<Garment>,
        200,
      ),
    );

    await assert.rejects(() => pollJob<Garment>("j_fail", undefined, 1), {
      message: "La imagen no es legible.",
    });
  });

  it("lanza Error seguro cuando completed tiene result null", async () => {
    mockFetch(() =>
      jsonResponse(
        {
          id: "j_null",
          status: "completed",
          step: "Listo",
          progress: 100,
          result: null,
          error: null,
        } satisfies JobState<Garment>,
        200,
      ),
    );

    await assert.rejects(() => pollJob<Garment>("j_null", undefined, 1), {
      message: "Nuestra IA terminó sin entregar un resultado válido.",
    });
  });
});

describe("Validaciones de frontera y demoData", () => {
  it("validateGarmentName valida vacío, longitud máxima y nombres válidos", () => {
    assert.equal(validateGarmentName("Chamarra azul"), null);
    assert.ok(validateGarmentName("   "));
    assert.ok(validateGarmentName("x".repeat(81)));
  });

  it("validateImageMeta valida tamaño y MIME permitido", () => {
    assert.equal(validateImageMeta(1024, "image/png"), null);
    assert.equal(validateImageMeta(1024, "image/jpeg"), null);
    assert.equal(validateImageMeta(1024, "image/webp"), null);
    assert.ok(validateImageMeta(0, "image/png"));
    assert.ok(validateImageMeta(MAX_UPLOAD_BYTES + 1, "image/png"));
    assert.ok(validateImageMeta(1024, "image/gif"));
  });

  it("buildDemoOutfits genera garment_ids que existen en el clóset entregado", () => {
    const closetIds = new Set(DEMO_INITIAL_GARMENTS.map((item) => item.id));
    const proposals = buildDemoOutfits(DEMO_INITIAL_GARMENTS, {
      anchor_garment_ids: ["g_01", "id_inexistente"],
      occasion: "Diario",
      season: "otono",
      style: "Editorial",
    });

    assert.ok(proposals.length > 0);
    for (const proposal of proposals) {
      assert.ok(proposal.garment_ids.length > 0);
      for (const id of proposal.garment_ids) {
        assert.equal(closetIds.has(id), true);
      }
    }
  });
});
