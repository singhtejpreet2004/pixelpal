// Character and weapon data, verbatim from the design handover
// (docs/HANDOVER.md §2/§5 and the prototype's CH / QUIPS / WP maps).
//
// These strings are the product's voice. Do not paraphrase, "improve", or
// sentence-case them — the lowercase and the punctuation are the joke.

/** Menu order everywhere the six characters are listed. */
export const CHARACTER_KEYS = ['suit', 'thot', 'nerd', 'cat', 'dog', 'desi'];

export const CHARACTERS = {
  suit: {
    name: 'SUIT GUY',
    desc: 'Middle management incarnate. Smells faintly of toner and ambition.',
    hobbies: 'speed-typing, mustache wax, TPS reports',
    hello: 'reporting for duty.',
    stat: 'ass licking',
    lvl: 5,
    breakSay: 'smoke break. five minutes.',
  },
  thot: {
    name: 'THOT CHICK',
    desc: 'Unbothered. Moisturized. In her lane. Replies when she feels like it.',
    hobbies: 'selfies, drama, breaking hearts',
    hello: 'omg hi. what do we want.',
    stat: 'aesthetics',
    lvl: 5,
    breakSay: 'touch-up. do NOT look at me.',
  },
  nerd: {
    name: 'NERD',
    desc: 'Straight-A overachiever. Has already read the docs. All of them. Twice.',
    hobbies: 'homework speedruns, mech keyboards, correcting you',
    hello: 'I have already read the docs.',
    stat: 'tech',
    lvl: 4,
    breakSay: 'stress cigarette. don’t tell mom.',
  },
  cat: {
    name: 'CAT',
    desc: 'A cat. It does not work for you. It tolerates you.',
    hobbies: 'screaming, knocking mugs off desks, naps',
    hello: 'meow.',
    stat: 'ignorance',
    lvl: 5,
    breakSay: '*grooming intensifies*',
  },
  dog: {
    name: 'DOG',
    desc: 'A dachshund. Unconditional support, zero code review.',
    hobbies: 'fetch, sunbeam naps, eating homework',
    hello: 'woof.',
    stat: 'loyalty',
    lvl: 5,
    breakSay: 'bone break. crunch crunch.',
  },
  desi: {
    name: 'DESI GIRL',
    desc: 'Main-character energy in a red kurta. Fixes your code AND your life choices.',
    hobbies: 'chai, auntie network intel, bollywood plot twists',
    hello: 'haan ji, bolo!',
    stat: 'drama',
    lvl: 5,
    breakSay: 'chai break. non-negotiable.',
  },
};

/** Idle mutters, 5 per character. */
export const QUIPS = {
  suit: ['synergy.', 'circling back on that.', 'my calendar has a calendar.', 'per my last email…', 'this is my hustle face.'],
  thot: ["I'm literally the moment.", 'this chat needs better lighting.', 'u up?', 'not me carrying this whole app.', 'be honest. cute right?'],
  nerd: ["actually, it's O(n log n).", 'I read ahead. sorry.', 'my keyboard is louder than my feelings.', 'have you tried the docs?', 'I have a spreadsheet for this.'],
  cat: ['meow.', 'mrrp?', '*stares at nothing*', '*knocks nothing over, yet*', 'feed me or perish.'],
  dog: ['ball?', '*wags*', 'I smelled something. investigating.', 'you are my favorite.', '*ear flops*'],
  desi: ['beta, use dark mode.', 'chai > coffee. fight me.', '*hums a 90s bollywood song*', 'haan haan, doing it.', 'drama? where??'],
};

/** W-key cycle order (HANDOVER §5). */
export const WEAPON_KEYS = ['whip', 'bat', 'slipper', 'gun', 'nerf'];

export const WEAPONS = {
  whip: {
    name: 'THE WHIP',
    flavor: 'Cracks like thunder. Fastest results.',
    scare: 'a WHIP?? okay okay!!',
    hit: 'AAAH OKAY OKAY OKAY',
    prompt: 'WORK FASTER AND GIVE ME THE RESULT',
    mult: 3,
    delay: 300,
  },
  bat: {
    name: 'THE BAT',
    flavor: 'Percussion-based management. Leaves them dazed.',
    scare: 'is that... a BAT.',
    hit: '*sees stars* yes boss.',
    prompt: 'DO IT AGAIN. PROPERLY. RIGHT NOW.',
    mult: 2,
    delay: 800,
  },
  slipper: {
    name: 'THE SLIPPER',
    flavor: 'Ancestral mom energy. Instant, devastating.',
    scare: 'NO. not the slipper.',
    hit: 'THE SLIPPER AAAAH',
    prompt: 'FINISH IT THIS INSTANT. DO NOT MAKE ME COME BACK THERE.',
    mult: 4,
    delay: 150,
  },
  gun: {
    name: 'THE GUN',
    flavor: '50/50 aim. Hit: session dies. Miss: effort dial.',
    scare: 'IS THAT A GUN???',
    hit: '',
    prompt: '',
    mult: 1,
    delay: 0,
  },
  nerf: {
    name: 'THE NERF',
    flavor: 'Foam diplomacy. Re-rolls the effort level.',
    scare: 'a nerf? …okay, fair.',
    hit: '',
    prompt: '',
    mult: 1,
    delay: 0,
  },
};

export const EFFORTS = ['low', 'medium', 'high', 'MAXIMUM'];
