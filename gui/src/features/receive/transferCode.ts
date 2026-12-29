/** Check the channel and separators locally, leaving word verification to the peer. */
export function isTransferCode(code: string): boolean {
  const [channel, ...words] = code.trim().split("-");
  return !!channel && /^\d+$/.test(channel) && Number(channel) <= 65535 &&
    words.length >= 3 && words.every(word => word.length > 0 && !/\s/.test(word));
}
