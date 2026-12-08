import type * as api from "./api";

export const KINDS: Record<api.IntegrationKind, { label: string; place: string }> = {
  stdio: { label: "A program on this machine", place: "Program" },
  http: { label: "A server at an address", place: "Address" },
};

export const STAGES = ["Connecting to the server", "Listing its tools"];

export const stageAt = (stage: api.IntegrationStage | undefined) => (stage === "listing" ? 1 : 0);

export const lastFailure = (error: string) => `Its last connection failed. ${error}`;
