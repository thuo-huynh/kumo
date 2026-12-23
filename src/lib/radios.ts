/** Radios the user has saved: what they start from, not their Tracks, so each time brings others. */
import { create } from "zustand";
import type { Seed } from "./radio";

export interface PickedSeed {
  id: string;
  name: string;
  seed: Seed;
  cover?: string;
}

export interface SavedRadio {
  id: string;
  name: string;
  seeds: PickedSeed[];
  percent: number;
}

const KEY = "kumo-radios";

function read(): SavedRadio[] {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(saved) ? saved.filter((r) => Array.isArray(r?.seeds) && r.seeds.length && typeof r.name === "string") : [];
  } catch {
    return [];
  }
}

export const useRadios = create(read);

function write(radios: SavedRadio[]) {
  localStorage.setItem(KEY, JSON.stringify(radios));
  useRadios.setState(radios, true);
}

/** The same seeds again change the one there is. */
export function saveRadio(seeds: PickedSeed[], percent: number) {
  const id = seeds.map((s) => s.id).toSorted().join(" ");
  const name = seeds.map((s) => s.name).join(", ");
  write([{ id, name, seeds, percent }, ...useRadios.getState().filter((r) => r.id !== id)]);
}

export const removeRadio = (id: string) => write(useRadios.getState().filter((r) => r.id !== id));
