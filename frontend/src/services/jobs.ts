import { JOB_POLL_INTERVAL_MS, JOB_POLL_MAX_ATTEMPTS } from "../constants.ts";
import type { JobState } from "../types/api.ts";
import { fetchJobState } from "./client.ts";

const ERR_JOB_TIMEOUT = "Nuestra IA tardó demasiado en responder. Intenta de nuevo.";
const ERR_JOB_FAILED = "No se pudo completar la tarea solicitada.";
const ERR_EMPTY_RESULT = "Nuestra IA terminó sin entregar un resultado válido.";

function waitMs(durationMs: number): Promise<void> {
  return new Promise((resolve) => {
    globalThis.setTimeout(resolve, durationMs);
  });
}

export async function pollJob<T>(
  jobId: string,
  onUpdate?: (state: JobState<T>) => void,
  pollIntervalMs = JOB_POLL_INTERVAL_MS,
): Promise<T> {
  for (let attempt = 0; attempt < JOB_POLL_MAX_ATTEMPTS; attempt += 1) {
    const state = await fetchJobState<T>(jobId);
    onUpdate?.(state);

    if (state.status === "completed") {
      if (state.result === null) {
        throw new Error(ERR_EMPTY_RESULT);
      }
      return state.result;
    }

    if (state.status === "failed") {
      throw new Error(state.error ?? ERR_JOB_FAILED);
    }

    await waitMs(pollIntervalMs);
  }

  throw new Error(ERR_JOB_TIMEOUT);
}
