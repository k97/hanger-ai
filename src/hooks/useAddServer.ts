import type { SwitchReply } from "../types/engineContext";
import type { AddOutcome, NewServer } from "../types/newServer";

// Stub for the red run: the real hook lands in the next commit.
export interface AddRequest {
  engines: { id: string; name: string }[];
  server: NewServer;
  project?: string;
  copyFrom?: string;
}
export interface AddApi {
  add: (engineId: string, server: NewServer, project?: string, copyFrom?: string) => Promise<SwitchReply>;
}
export function useAddServer(_api?: AddApi) {
  return {
    outcomes: [] as AddOutcome[],
    adding: false,
    request: null as AddRequest | null,
    add: async (_req: AddRequest): Promise<AddOutcome[] | null> => null,
    retry: async (_engineId: string): Promise<AddOutcome[] | null> => null,
    reset: () => {},
  };
}
