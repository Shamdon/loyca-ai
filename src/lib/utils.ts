import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";
import { invoke } from "@tauri-apps/api/core";
import type { GlobalConfig } from "./types";

export function debounce<T extends (...args: any[]) => void>(
  func: T,
  wait: number,
): T {
  let timeout: ReturnType<typeof setTimeout>;
  return ((...args: any[]) => {
    clearTimeout(timeout);
    timeout = setTimeout(() => func(...args), wait);
  }) as T;
}

export async function getAndLoadConfig(globalConfig: GlobalConfig) {
  const sqlGlobalConfig = await invoke<GlobalConfig>("get_global_config");

  if (sqlGlobalConfig.api_key) {
    globalConfig.api_key = sqlGlobalConfig.api_key;
  }
  if (sqlGlobalConfig.base_url) {
    globalConfig.base_url = sqlGlobalConfig.base_url;
  }
  if (sqlGlobalConfig.provider) {
    globalConfig.provider = sqlGlobalConfig.provider;
  }
  if (sqlGlobalConfig.model) {
    globalConfig.model = sqlGlobalConfig.model;
  }
}

// Shadcn related
export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}

// eslint-disable-next-line @typescript-eslint/no-explicit-any
export type WithoutChild<T> = T extends { child?: any } ? Omit<T, "child"> : T;
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export type WithoutChildren<T> = T extends { children?: any }
  ? Omit<T, "children">
  : T;
export type WithoutChildrenOrChild<T> = WithoutChildren<WithoutChild<T>>;
export type WithElementRef<T, U extends HTMLElement = HTMLElement> = T & {
  ref?: U | null;
};
