// The kind's dot of an item, which gives way to a checkbox while the item can be or is selected.
import { KindDot } from "../../design/ui";

export function PickDot(props: {
  kind: string;
  title: string;
  chosen: boolean;
  tabIndex?: number;
  onPick: (range: boolean) => void;
}) {
  return (
    <span className="pick-dot">
      <KindDot kind={props.kind} />
      <input
        type="checkbox"
        className="reveal"
        aria-label={`Select ${props.title}`}
        tabIndex={props.tabIndex}
        checked={props.chosen}
        // The click says whether Shift was held.
        onChange={() => {}}
        onClick={(e) => {
          e.stopPropagation();
          props.onPick(e.shiftKey);
        }}
        onDoubleClick={(e) => e.stopPropagation()}
      />
    </span>
  );
}
