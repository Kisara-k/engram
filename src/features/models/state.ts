// Which part of Settings shows, and whether a task has a model to run on.
import { useEffect, useState } from "react";
import { create } from "zustand";
import type { ModelsData } from "../../agent-kit/models/types";
import { api, errorMessage } from "../../core/api";
import { useStore } from "../../core/store";

export const ASSISTANT = "engram.assistant";
export const ADD_SOURCE = "engram.add_source";

export type SettingsPart = "general" | "kinds" | "appearance" | "models";
export const useSettingsPart = create<{ part: SettingsPart }>(() => ({ part: "general" }));

export function openModels() {
  useSettingsPart.setState({ part: "models" });
  useStore.getState().set({ settingsOpen: true });
}

/**
 * Why the task cannot run, in the library's words; null when it can and undefined while that is
 * being read. Read again each time Settings closes.
 */
export function useTaskProblem(task: string): string | null | undefined {
  const settingsOpen = useStore((s) => s.settingsOpen);
  const [problem, setProblem] = useState<string | null>();
  useEffect(() => {
    if (settingsOpen) return;
    let live = true;
    api
      .modelsUi("get", {})
      .then((data) => {
        if (live) setProblem((data as ModelsData).tasks[task]?.resolved?.problem?.message ?? null);
      })
      .catch((e) => {
        if (live) setProblem(errorMessage(e));
      });
    return () => {
      live = false;
    };
  }, [task, settingsOpen]);
  return problem;
}
