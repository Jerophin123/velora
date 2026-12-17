/** How far back the charts look. */
export const DAYS = 30;

/** The local start of each of the last days, today included, and the end of today. */
export function dayStarts(now: Date, days = DAYS): number[] {
  const start = (offset: number) =>
    new Date(now.getFullYear(), now.getMonth(), now.getDate() + offset).getTime();
  return Array.from({ length: days + 1 }, (_, index) => start(index - days + 1));
}

/** A round number at or above the largest value, which halves into a whole one. */
export function scaleTop(largest: number): number {
  if (largest <= 2) return 2;
  const unit = 10 ** Math.floor(Math.log10(largest));
  const top = [1, 2, 4, 6, 8, 10].map((step) => step * unit).find((value) => value >= largest);
  return top! % 2 === 0 ? top! : top! + 1;
}
