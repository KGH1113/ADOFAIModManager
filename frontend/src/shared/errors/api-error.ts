/** What the engine reported when an install failed. Codes match Engine InstallFailureCode. */
export interface EngineFailure {
  code: string | null;
  message: string;
  path: string | null;
  detail: string | null;
  /** True when the engine put every changed file back, false when it could not, null when nothing changed. */
  rolledBack: boolean | null;
  drive: string | null;
  freeBytes: number | null;
  requiredBytes: number | null;
}
export class ApiError extends Error {
  constructor(
    message: string,
    readonly code = "operation_failed",
    readonly failure: EngineFailure | null = null,
  ) {
    super(message);
    this.name = "ApiError";
  }
}
export function errorMessage(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}
