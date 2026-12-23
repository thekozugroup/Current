import { locale } from "nsh";

// The one way numbers are written on screen: as the system's language writes them, as far as the app
// carries that language (`nsh.json`), and in English otherwise.

const minus = "\u2212";

/** A whole number as the system writes it: "1,234". */
export const whole = (value: number): string => new Intl.NumberFormat(locale()).format(value);

/** A number with as many decimals as asked for, as the system writes it: "0.53". */
export const decimal = (value: number, digits: number): string =>
  new Intl.NumberFormat(locale(), { minimumFractionDigits: digits, maximumFractionDigits: digits }).format(value);

/** "1 person", "3 people". */
export const counted = (count: number, one: string, many: string): string =>
  `${whole(count)} ${count === 1 ? one : many}`;
export const people = (count: number): string => counted(count, "person", "people");

const asPercent = (share: number, digits: number): string =>
  new Intl.NumberFormat(locale(), { style: "percent", maximumFractionDigits: digits }).format(share);
/** A share as a whole percentage: "54%". */
export const percent = (share: number): string => asPercent(share, 0);
/** The same with the decimal someone typed, where it has one: "33.5%". */
export const exactPercent = (share: number): string => asPercent(share, 1);

const withSign = (value: number, text: string): string => (value === 0 ? text : `${value > 0 ? "+" : minus}${text}`);

/** A score with its sign and two decimals: "+0.12". */
export function signed(score: number, digits = 2): string {
  const rounded = Number(score.toFixed(digits));
  return withSign(rounded, decimal(Math.abs(rounded), digits));
}

/** A difference between two shares in whole points: "+12", "−9", "0". */
export function signedPoints(delta: number): string {
  const points = Math.round(delta * 100);
  return withSign(points, whole(Math.abs(points)));
}

/** A change in share, in words: "+18 points", "No change". */
export function changeText(delta: number): string {
  const points = Math.round(delta * 100);
  if (points === 0) return "No change";
  return `${signedPoints(delta)} ${Math.abs(points) === 1 ? "point" : "points"}`;
}

const upTo = (value: number, digits: number): string =>
  new Intl.NumberFormat(locale(), { maximumFractionDigits: digits }).format(value).replace(/^-/, minus);
/** A plain number of a scale: "6.8", "7". */
export const plain = (value: number): string => upTo(value, 1);
/** A number someone typed, as exact as they typed it: "0.75". */
export const exact = (value: number): string => upTo(value, 3);
/** A share with its count, for where the total stands elsewhere: "54% · 15". */
export const shareAndCount = ({ share, count }: { share: number; count: number }): string => `${percent(share)} · ${whole(count)}`;
