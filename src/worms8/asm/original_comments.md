The WORMS-8 game runs entirely in Rust (Game struct), but the VM exists with powerful opcodes that aren't being     
  used. The current "proof" is meaningless - just fake NOPs.                                                          
                                                                                                                      
  Recommended Solution: Hybrid Approach (Option 3)                                                                    
                                                                                                                      
  Keep game logic in Rust for performance, but call VM for critical provable operations:                              
  ┌────────────────────┬───────────────────┬─────────────────────────────────┐                                        
  │     Operation      │     VM Opcode     │        What Gets Proven         │                                        
  ├────────────────────┼───────────────────┼─────────────────────────────────┤                                        
  │ Terrain explosion  │ F010 EXPLODE      │ Crater is correct size/position │                                        
  ├────────────────────┼───────────────────┼─────────────────────────────────┤                                        
  │ Terrain collapse   │ F011 COLLAPSE     │ Gravity applied correctly       │                                        
  ├────────────────────┼───────────────────┼─────────────────────────────────┤                                        
  │ Collision check    │ F012 TSAMPLE      │ Hit detection accurate          │                                        
  ├────────────────────┼───────────────────┼─────────────────────────────────┤                                        
  │ Physics velocity   │ F020-F023         │ Gravity, wind, bounce correct   │                                        
  ├────────────────────┼───────────────────┼─────────────────────────────────┤                                        
  │ Damage calculation │ F032-F033 MUL/DIV │ Distance falloff accurate       │                                        
  ├────────────────────┼───────────────────┼─────────────────────────────────┤                                        
  │ Angle calculation  │ F034-F035 SIN/COS │ Trajectories correct            │                                        
  └────────────────────┴───────────────────┴─────────────────────────────────┘                                        
  Estimated Performance                                                                                               
                                                                                                                      
  - ~10,000 VM operations per game (vs millions for full VM approach)                                                 
  - ~200ms proving time at 50 kHz                                                                                     
  - Practical for post-game proof generation                                                                          
                                                                                                                      
  Implementation Plan                                                                                                 
                                                                                                                      
  Phase 1: Add VM to Game struct, instrument critical ops    (2-3 days)                                               
  Phase 2: Collect real traces during gameplay               (1-2 days)                                               
  Phase 3: Wire up prover to use real traces                 (1 day)                                                  
  Phase 4: Add meaningful constraints for physics/damage     (2-3 days)                                               
  Phase 5: Public data and verification                      (1 day)                                                  
                                                                                                                      
  What This Proves                                                                                                    
                                                                                                                      
  Given:                                                                                                              
  - Initial seed (public) → determines terrain, wind                                                                  
  - Player inputs (committed)                                                                                         
  - Game rules (in VM constraints)                                                                                    
                                                                                                                      
  The proof guarantees: "This winner is correct according to the game rules"  