import { invoke } from "@tauri-apps/api/core";
import type { ServerStatus } from "./api";

export function farmManagementAllowed(state: ServerStatus["state"]): boolean {
  return state === "stopped";
}

export interface Farm {
  id: string;
  label: string | null;
  name: string | null;
  level: number;
  coins: number;
  diamonds: number;
  createdAt: string;
  archived: boolean;
}

export interface FarmState {
  selected: string;
  farms: Farm[];
  storage: "file" | "sqlite";
}

export const farms = {
  list: () => invoke<FarmState>("farm_list"),
  create: (label: string) => invoke<FarmState>("farm_create", { label }),
  duplicate: (id: string, label: string) => invoke<FarmState>("farm_duplicate", { id, label }),
  rename: (id: string, label: string) => invoke<FarmState>("farm_rename", { id, label }),
  select: (id: string) => invoke<FarmState>("farm_select", { id }),
  archive: (id: string, archived: boolean) => invoke<FarmState>("farm_archive", { id, archived }),
};
