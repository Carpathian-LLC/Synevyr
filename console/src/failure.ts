import { createSignal } from "solid-js";

import * as api from "./api";

export interface FormFailure {
  fail: (error: unknown) => void;
  clear: () => void;
  errorAt: (field: string) => string | undefined;
  clearAt: (field: string) => void;
  clearInside: (parent: string) => void;
  banner: () => string | undefined;
}

export function createFormFailure(onScreen: () => readonly string[]): FormFailure {
  const [failure, setFailure] = createSignal<api.Failure>();
  return {
    fail: (error) => setFailure(api.failureOf(error)),
    clear: () => setFailure(),
    errorAt: (field) => {
      const failed = failure();
      return failed?.field === field ? failed.message : undefined;
    },
    clearAt: (field) => {
      if (failure()?.field === field) setFailure();
    },
    clearInside: (parent) => {
      if (failure()?.field?.startsWith(`${parent}/`)) setFailure();
    },
    banner: () => {
      const failed = failure();
      const shown = failed?.field !== undefined && onScreen().includes(failed.field);
      return shown ? undefined : failed?.message;
    },
  };
}
