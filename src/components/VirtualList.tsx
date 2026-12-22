import { useVirtualizer } from "@tanstack/react-virtual";
import { useLayoutEffect, useRef, useState, type ReactNode } from "react";

/** Lists this short render whole; longer ones only render the rows in view. */
const THRESHOLD = 50;

export function VirtualList({
  count,
  rowHeight,
  row,
}: {
  count: number;
  rowHeight: number;
  row: (index: number) => ReactNode;
}) {
  if (count <= THRESHOLD) {
    return (
      <ul>
        {Array.from({ length: count }, (_, i) => (
          <li key={i} style={{ height: rowHeight }}>
            {row(i)}
          </li>
        ))}
      </ul>
    );
  }
  return <Windowed count={count} rowHeight={rowHeight} row={row} />;
}

function Windowed({ count, rowHeight, row }: Parameters<typeof VirtualList>[0]) {
  const ref = useRef<HTMLUListElement>(null);
  const [margin, setMargin] = useState(0);
  const scroller = () => ref.current?.closest<HTMLElement>("[data-scroll]") ?? null;

  useLayoutEffect(() => {
    const parent = scroller();
    if (!ref.current || !parent) return;
    setMargin(ref.current.getBoundingClientRect().top - parent.getBoundingClientRect().top + parent.scrollTop);
  }, [count]);

  const virtual = useVirtualizer({
    count,
    getScrollElement: scroller,
    estimateSize: () => rowHeight,
    overscan: 8,
    scrollMargin: margin,
  });

  return (
    <ul ref={ref} className="relative" style={{ height: virtual.getTotalSize() }}>
      {virtual.getVirtualItems().map((item) => (
        <li
          key={item.key}
          className="absolute inset-x-0 top-0"
          style={{ height: rowHeight, transform: `translateY(${item.start - margin}px)` }}
        >
          {row(item.index)}
        </li>
      ))}
    </ul>
  );
}
