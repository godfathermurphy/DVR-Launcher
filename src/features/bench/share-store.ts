import { create } from "zustand"

export interface ShareTarget {
  repo: string
  at: number
}

export const useShare = create<{ target: ShareTarget | null; open(target: ShareTarget): void; close(): void }>((set) => ({
  target: null,
  open: (target) => set({ target }),
  close: () => set({ target: null }),
}))
