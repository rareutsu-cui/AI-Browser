import { create } from 'zustand';

interface BrowserLoadingState {
  browserLoadings: Record<string, boolean>;
  setBrowserLoading: (browserId: string, isLoading: boolean) => void;
  /** 読み込んである AI の ID。ここに無いものは休んでいる */
  loadedBrowserIds: string[];
  setLoadedBrowserIds: (ids: string[]) => void;
}

export const useBrowserLoadingStore = create<BrowserLoadingState>((set) => ({
  browserLoadings: {},
  loadedBrowserIds: [],
  setLoadedBrowserIds: (loadedBrowserIds) => set({ loadedBrowserIds }),
  setBrowserLoading: (browserId, isLoading) => {
    set((state) => {
      if (state.browserLoadings[browserId] === isLoading) return state;
      return {
        browserLoadings: { ...state.browserLoadings, [browserId]: isLoading },
      };
    });
  },
}));
