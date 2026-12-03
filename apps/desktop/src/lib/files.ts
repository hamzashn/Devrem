import { ask } from "@tauri-apps/plugin-dialog";
import i18n from "../i18n";
import { emptyDocument } from "../editor/types";
import { loadDocument, markSaved, useEditor } from "../store/editor";
import { stopSimulation } from "../store/sim";
import { showNotice } from "../store/notice";
import { isTauri, pickOpenDocument, pickSavePath, saveDocumentFile } from "./ipc";
import { describeError } from "./errors";
import type { Example } from "./examples";
import { fitToContent } from "./view";
import { closeGallery } from "../store/ui";

function baseName(path: string): string {
  const file = path.split(/[\\/]/).pop() ?? path;
  return file.replace(/\.dvrm$/i, "");
}

/** Kaydedilmemiş değişiklik varsa kullanıcıya sorar. */
async function confirmDiscard(): Promise<boolean> {
  if (!useEditor.getState().dirty) return true;
  if (!isTauri()) return window.confirm(i18n.t("dialogs.discard"));
  return ask(i18n.t("dialogs.discard"), { title: "Devrem", kind: "warning" });
}

export async function newDocument() {
  if (!(await confirmDiscard())) return;
  await stopSimulation();
  loadDocument(emptyDocument(i18n.t("app.untitled")), null);
}

/** Galeriden bir örneği yeni (kaydedilmemiş) belge olarak açar. */
export async function openExample(example: Example) {
  if (!(await confirmDiscard())) return;
  await stopSimulation();
  loadDocument(structuredClone(example.doc), null);
  closeGallery();
  requestAnimationFrame(() => fitToContent());
}

export async function openDocument() {
  if (!isTauri() || !(await confirmDiscard())) return;
  try {
    const opened = await pickOpenDocument();
    if (!opened) return;
    await stopSimulation();
    loadDocument(opened.document, opened.path);
  } catch (e) {
    showNotice("error", describeError(e));
  }
}

/** Belgeyi kaydeder; başarılıysa `true` döner. */
export async function saveDocument(saveAs = false): Promise<boolean> {
  if (!isTauri()) return false;
  const { doc, filePath } = useEditor.getState();
  try {
    let path = filePath;
    if (!path || saveAs) {
      path = await pickSavePath("document", doc.meta.name);
      if (!path) return false;
    }
    const name = baseName(path);
    await saveDocumentFile(path, { ...doc, meta: { ...doc.meta, name } });
    markSaved(path, name);
    showNotice("info", i18n.t("notices.saved", { name }));
    return true;
  } catch (e) {
    showNotice("error", describeError(e));
    return false;
  }
}
