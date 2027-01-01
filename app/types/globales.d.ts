// Noms posés par Vite, Tauri, le navigateur ou les tests, que TypeScript ne connaît pas.
declare const __POINTO_WEB__: boolean;

interface Window {
  __TAURI__?: any;
  __photosFactices?: string[];
  showOpenFilePicker?: (options?: any) => Promise<any[]>;
  showSaveFilePicker?: (options?: any) => Promise<any>;
}
interface Navigator {
  standalone?: boolean;
}
