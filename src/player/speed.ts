import { create } from "zustand";

/** The speed the Player wants now: the Jam host's, or the user's own for this kind of Track. */
export const useSpeed = create(() => ({ speed: 1 }));
