Here's the breakdown for sprite design in WORMS-8:

## Display Specs
- **Resolution**: 320×200 pixels
- **Colors**: 256 (8-bit indexed palette)
- **Current worms**: 6×8 pixel rectangles (very basic)

## Recommended Sprite Sizes

| Size | Pros | Cons | Best For |
|------|------|------|----------|
| **8×8** | Classic, fast | Very limited detail | Minimalist style |
| **12×12** | Good balance | Square shape | Simple but recognizable |
| **12×16** | Worm-like proportions | Moderate detail | **Recommended** |
| **16×16** | Classic sprite size, good detail | Takes more screen space | Detailed worms |
| **16×20** | Tall, expressive | Larger footprint | Most detail |

## My Recommendation: **12×16 pixels**

This gives you:
- Enough height for a worm body + head
- Room for ~4 team color shades
- Space for simple expressions/poses
- ~20 worms could fit on screen without crowding

## Palette (already set up)
```
Team colors (4 shades each):
  Team 0 (Red):    176-179
  Team 1 (Blue):   180-183
  Team 2 (Green):  184-187
  Team 3 (Yellow): 188-191
  
Outlines/details: 0 (black), 15 (white)
```

## Example 12×16 Worm Layout
```
    ████      <- Head (4px wide)
   ██████     <- Face area (eyes here)
    ████      <- Neck
   ██████     <- Body
  ████████    <- Body (widest)
   ██████     <- Body
    ████      <- Tail taper
     ██       <- Tail tip
```

Would you like me to implement a sprite system with:
1. Sprite data format (byte arrays or a simple editor-friendly format)
2. Multiple animation frames (idle, walk, aim up/down, hurt)
3. Horizontal flipping for facing direction
4. A few example worm sprites to start with?