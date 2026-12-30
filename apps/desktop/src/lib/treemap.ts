export interface TreemapDatum {
  key: string;
  label: string;
  value: number;
}

export interface TreemapRect extends TreemapDatum {
  x: number;
  y: number;
  width: number;
  height: number;
}

/**
 * Squarified-style binary treemap layout. Items with non-positive or invalid
 * values are ignored; the returned rectangles cover the full width x height
 * area exactly once, sized proportionally to their values.
 */
export function layoutTreemap(
  datums: readonly TreemapDatum[],
  width: number,
  height: number,
): TreemapRect[] {
  if (!(width > 0) || !(height > 0)) return [];
  const items = datums
    .filter((datum) => Number.isFinite(datum.value) && datum.value > 0)
    .slice()
    .sort((a, b) => b.value - a.value);
  if (items.length === 0) return [];
  return split(items, 0, 0, width, height);
}

function valueSum(items: readonly TreemapDatum[]): number {
  return items.reduce((sum, item) => sum + item.value, 0);
}

function split(
  items: readonly TreemapDatum[],
  x: number,
  y: number,
  width: number,
  height: number,
): TreemapRect[] {
  if (items.length === 1) {
    return [{ ...items[0], x, y, width, height }];
  }

  const total = valueSum(items);
  let splitAt = 1;
  let bestDifference = Number.POSITIVE_INFINITY;
  let running = 0;
  for (let index = 0; index < items.length - 1; index += 1) {
    running += items[index].value;
    const difference = Math.abs(running - total / 2);
    if (difference < bestDifference) {
      bestDifference = difference;
      splitAt = index + 1;
    }
  }

  const left = items.slice(0, splitAt);
  const right = items.slice(splitAt);
  const ratio = valueSum(left) / total;

  if (width >= height) {
    const leftWidth = width * ratio;
    return [
      ...split(left, x, y, leftWidth, height),
      ...split(right, x + leftWidth, y, width - leftWidth, height),
    ];
  }

  const topHeight = height * ratio;
  return [
    ...split(left, x, y, width, topHeight),
    ...split(right, x, y + topHeight, width, height - topHeight),
  ];
}
