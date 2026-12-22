// A formula. KaTeX and its style sheet are loaded with the first one.
import { useEffect, useRef } from "react";
import { md } from "../core/markdown";

export function Formula(props: { tex: string; display: boolean }) {
  const { tex, display } = props;
  const box = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    let alive = true;
    void Promise.all([import("katex"), import("katex/dist/katex.min.css")]).then(([katex]) => {
      if (alive && box.current)
        katex.default.render(tex, box.current, { displayMode: display, throwOnError: false, trust: false });
    });
    return () => {
      alive = false;
    };
  }, [tex, display]);
  return (
    <span ref={box} className={display ? md.mathBlock : md.math}>
      {tex}
    </span>
  );
}
