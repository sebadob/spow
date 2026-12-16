/**
 * v2 protocol constants. The round count is fixed by the protocol, so it is not part of the
 * challenge string.
 */
const V2_ROUNDS = 4;
const V2_ROUND_DIFFICULTY_OFFSET = 2;

/**
 * Returns true when the given SHA-256 digest has the requested number of leading zero bits.
 * @param {ArrayBuffer} hash the digest buffer
 * @param {number} difficulty the number of required leading zero bits
 * @return {boolean}
 */
function hasLeadingZeros(hash, difficulty) {
  const sliceLength = difficulty / 8 + 1;
  const bits = [128, 64, 32, 16, 8, 4, 2, 1];
  const view = new Int8Array(hash.slice(0, sliceLength));

  let bit = 0;
  while (bit < difficulty) {
    // This looks confusing, but it actually reads the bit from the given position
    const value = view[bit >> 3] & bits[bit % 8] ? 1 : 0;
    if (value === 1) {
      return false;
    }
    bit += 1;
  }
  return true;
}

/**
 * Calculates the Proof of Work for the given challenge
 * @param {string} challenge
 * @return {Promise<string | undefined>} the calculated PoW
 */
export async function powWorkJs(challenge) {
  if (challenge.length < 5) {
    console.error("Invalid PoW challenge input length");
    return undefined;
  }

  const version = challenge[0];
  const difficulty = parseInt(challenge.slice(2, 4));

  let rounds;
  let roundDifficulty;
  if (version === "1") {
    rounds = 1;
    roundDifficulty = difficulty;
  } else if (version === "2") {
    rounds = V2_ROUNDS;
    roundDifficulty = difficulty - V2_ROUND_DIFFICULTY_OFFSET;
  } else {
    console.error("Unknown PoW challenge version");
    return undefined;
  }

  // v1 is a single round at full difficulty, v2 chains V2_ROUNDS rounds at a reduced difficulty,
  // each solution separated by ':'.
  let solved = challenge;
  for (let round = 0; round < rounds; round++) {
    let counter = 0;
    while (true) {
      const value = solved + counter;
      const data = new TextEncoder().encode(value);
      const hash = await crypto.subtle.digest("SHA-256", data);

      if (hasLeadingZeros(hash, roundDifficulty)) {
        solved = value;
        break;
      }
      counter += 1;
    }

    if (round < rounds - 1) {
      solved += ":";
    }
  }

  return solved;
}
