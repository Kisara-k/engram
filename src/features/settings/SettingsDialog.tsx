// Settings: the AI model provider, appearance, and the open vault.
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { Check, FolderOpen, LoaderCircle, LogOut, PlugZap } from "lucide-react";
import { useState } from "react";
import { api, errorMessage } from "../../core/api";
import { useStore } from "../../core/store";
import { Dialog } from "../../design/ui";

const DEFAULT_LOOK = { base_tint: "#1e3a30", accent: "#5fd3a8", solid: false };

export function SettingsDialog() {
  const info = useStore((s) => s.info)!;
  const { setInfo, fail, toast, set } = useStore.getState();
  const [baseUrl, setBaseUrl] = useState(info.settings.provider.base_url);
  const [model, setModel] = useState(info.settings.provider.model);
  const [key, setKey] = useState("");
  const [models, setModels] = useState<string[]>([]);
  const [test, setTest] = useState<{ state: "idle" | "busy" | "ok" | "error"; text: string }>({
    state: "idle",
    text: "",
  });
  const look = info.settings.appearance;

  const close = () => set({ settingsOpen: false });

  /** Stores the address, the model and, when one was typed, the key. */
  const saveProvider = async () => {
    let next = await api.settingsSet({ provider: { base_url: baseUrl, model } });
    if (key) {
      next = await api.setKey(key);
      setKey("");
    }
    setInfo(next);
    return next;
  };

  const runTest = async () => {
    setTest({ state: "busy", text: "" });
    try {
      await saveProvider();
      const found = await api.providerTest(baseUrl);
      setModels(found);
      if (!model.trim() && found.length > 0) setModel(found[0]);
      setTest({
        state: "ok",
        text: `Connected. ${found.length} ${found.length === 1 ? "model" : "models"} available.`,
      });
    } catch (e) {
      setTest({ state: "error", text: errorMessage(e) });
    }
  };

  const save = async () => {
    try {
      await saveProvider();
      toast("Settings saved.", "ok");
      close();
    } catch (e) {
      fail(e);
    }
  };

  const setLook = (change: Partial<typeof look>) =>
    api
      .settingsSet({ appearance: { ...look, ...change } })
      .then(setInfo)
      .catch(fail);

  const dirty =
    baseUrl !== info.settings.provider.base_url || model !== info.settings.provider.model || key !== "";

  return (
    <Dialog
      title="Settings"
      onClose={close}
      foot={
        <>
          <button type="button" className="quiet-button" onClick={close}>
            {dirty ? "Cancel" : "Close"}
          </button>
          <button type="button" className="primary-button" disabled={!dirty} onClick={save}>
            Save
          </button>
        </>
      }
    >
      <div className="settings-group">
        <h3>AI model</h3>
        <p className="hint">
          Used for ingesting sources, asking questions and suggesting connections. Any provider with an
          OpenAI-compatible address works, including a model running on this computer. Note text is sent only
          to this address.
        </p>
        <label className="field">
          Provider address
          <input
            value={baseUrl}
            onChange={(e) => setBaseUrl(e.target.value)}
            placeholder="For example: http://localhost:11434/v1"
            spellCheck={false}
          />
        </label>
        <div className="row" style={{ alignItems: "end" }}>
          <label className="field grow">
            Model
            <input
              value={model}
              onChange={(e) => setModel(e.target.value)}
              list="engram-models"
              placeholder="Model name"
              spellCheck={false}
            />
            <datalist id="engram-models">
              {models.map((m) => (
                <option key={m} value={m} />
              ))}
            </datalist>
          </label>
          <label className="field grow">
            API key
            <input
              type="password"
              value={key}
              onChange={(e) => setKey(e.target.value)}
              placeholder={info.has_key ? "Stored. Type to replace it" : "Leave empty if none is needed"}
              autoComplete="off"
            />
          </label>
        </div>
        <div className="row">
          <button
            type="button"
            className="soft-button"
            disabled={!baseUrl.trim() || test.state === "busy"}
            onClick={runTest}
          >
            {test.state === "busy" ? <LoaderCircle className="spin" aria-hidden /> : <PlugZap aria-hidden />}
            Test connection
          </button>
          <span
            className="grow hint"
            role="status"
            style={test.state === "error" ? { color: "var(--danger)" } : undefined}
          >
            {test.state === "ok" && (
              <Check aria-hidden style={{ width: 13, height: 13, verticalAlign: -2, marginRight: 4 }} />
            )}
            {test.text || "The key is kept in Windows Credential Manager, not in a file."}
          </span>
          {info.has_key && (
            <button
              type="button"
              className="quiet-button small danger"
              onClick={() =>
                api
                  .setKey("")
                  .then(setInfo)
                  .then(() => toast("Removed the stored key."))
                  .catch(fail)
              }
            >
              Remove key
            </button>
          )}
        </div>
      </div>

      <div className="settings-group">
        <h3>Appearance</h3>
        <div className="row wrap" style={{ gap: 16 }}>
          <label className="field">
            Background tint
            <input
              type="color"
              value={look.base_tint}
              onChange={(e) => void setLook({ base_tint: e.target.value })}
            />
          </label>
          <label className="field">
            Accent
            <input
              type="color"
              value={look.accent}
              onChange={(e) => void setLook({ accent: e.target.value })}
            />
          </label>
          <label className="check-row">
            <input
              type="checkbox"
              checked={look.solid}
              onChange={(e) => void setLook({ solid: e.target.checked })}
            />
            Solid panels (no transparency)
          </label>
          <span className="grow" />
          <button type="button" className="quiet-button small" onClick={() => void setLook(DEFAULT_LOOK)}>
            Reset
          </button>
        </div>
      </div>

      {info.vault && (
        <div className="settings-group">
          <h3>Vault</h3>
          <div className="row">
            <span className="grow ellipsis muted" title={info.vault.root}>
              {info.vault.root}
            </span>
            <button
              type="button"
              className="soft-button small"
              onClick={() => void revealItemInDir(info.vault!.root).catch(fail)}
            >
              <FolderOpen aria-hidden /> Show in Explorer
            </button>
            <button
              type="button"
              className="soft-button small"
              onClick={async () => {
                await useStore.getState().flush?.();
                api
                  .vaultClose()
                  .then((next) => {
                    close();
                    setInfo(next);
                  })
                  .catch(fail);
              }}
            >
              <LogOut aria-hidden /> Switch vault
            </button>
          </div>
          <p className="hint">
            The vault is a plain folder of Markdown files. It opens in Obsidian or any editor, and nothing in
            it depends on Engram.
          </p>
        </div>
      )}
    </Dialog>
  );
}
