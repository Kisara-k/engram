// Fenced code, coloured by the same grammars as the editor, loaded on demand.
import { LanguageDescription } from "@codemirror/language";
import { languages } from "@codemirror/language-data";
import { classHighlighter, highlightCode } from "@lezer/highlight";
import { type ReactNode, useEffect, useState } from "react";
import { md } from "../core/markdown";

export function CodeBlock(props: { code: string; language: string; line?: number }) {
  const { code, language } = props;
  const [coloured, setColoured] = useState<ReactNode[] | null>(null);

  useEffect(() => {
    let alive = true;
    setColoured(null);
    const found = language && LanguageDescription.matchLanguageName(languages, language, true);
    if (!found) return;
    void found.load().then(({ language: grammar }) => {
      const out: ReactNode[] = [];
      highlightCode(
        code,
        grammar.parser.parse(code),
        classHighlighter,
        (text, classes) =>
          out.push(
            classes ? (
              <span key={out.length} className={classes}>
                {text}
              </span>
            ) : (
              text
            ),
          ),
        () => out.push("\n"),
      );
      if (alive) setColoured(out);
    });
    return () => {
      alive = false;
    };
  }, [code, language]);

  return (
    <pre className={md.codeBlock} data-line={props.line}>
      <code>{coloured ?? code}</code>
    </pre>
  );
}
