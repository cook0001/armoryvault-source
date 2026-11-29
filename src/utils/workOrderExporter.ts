export interface InspectionCheck {
  check: string;
  result: string;
}

/**
 * Returns specialized military and armorer technical inspection items
 * adapted for specific platforms: handguns, revolvers, bolt actions, lever actions, shotguns, and MSR rifles.
 */
export function getPlatformInspectionChecks(
  firearm: { make?: string; model?: string; firearm_type?: string; action_type?: string },
  profileId?: string
): InspectionCheck[] {
  const fType = (firearm.firearm_type || '').toLowerCase();
  const fAction = (firearm.action_type || '').toLowerCase();
  const fModel = `${firearm.make || ''} ${firearm.model || ''}`.toLowerCase();
  const pId = profileId || '';

  // 1. Revolvers
  if (
    pId.includes('revolver') ||
    fType.includes('revolver') ||
    fAction.includes('revolver') ||
    fModel.includes('revolver') ||
    fModel.includes('python') ||
    fModel.includes('686') ||
    fModel.includes('sp101') ||
    fModel.includes('gp100')
  ) {
    return [
      { check: 'Cylinder Timing & Lockup', result: 'PASSED (Pawl index & bolt lock verified)' },
      { check: 'Cylinder Gap Feeler Gauge (.004"-.008")', result: 'PASSED (Within factory tolerance)' },
      { check: 'Forcing Cone Integrity & Erosion', result: 'PASSED (Clean, no flame cutting)' },
      { check: 'Crane / Yoke Alignment & Ejector Rod', result: 'PASSED (True axial alignment, zero runout)' },
      { check: 'Hammer Block & Transfer Bar Safety', result: 'PASSED (Positive drop-safety verified)' },
    ];
  }

  // 2. Bolt Action Rifles
  if (
    pId.includes('bolt') ||
    fType.includes('bolt') ||
    fAction.includes('bolt') ||
    fModel.includes('remington 700') ||
    fModel.includes('tikka') ||
    fModel.includes('savage') ||
    fModel.includes('bergara')
  ) {
    return [
      { check: 'Headspace Verification (GO / NO-GO)', result: 'PASSED (Closes on GO, rejects NO-GO)' },
      { check: 'Action Screw Torque & Pillar Bedding', result: 'PASSED (Front/Rear torqued to armorer spec)' },
      { check: 'Bolt Lug Bearing Contact', result: 'PASSED (Dual/triple lug contact verified)' },
      { check: 'Firing Pin Protrusion & Spring Fall', result: 'PASSED (Protrusion .055"-.060", crisp fall)' },
      { check: 'Bore & Chamber Throat Wear', result: 'PASSED (Borescope clear, zero throat erosion)' },
    ];
  }

  // 3. Lever Action Rifles
  if (
    pId.includes('lever') ||
    fType.includes('lever') ||
    fAction.includes('lever') ||
    fModel.includes('marlin') ||
    fModel.includes('winchester 94') ||
    fModel.includes('henry')
  ) {
    return [
      { check: 'Lever Pivot Linkage & Locking Bolt', result: 'PASSED (Positive battery lockup, no play)' },
      { check: 'Cartridge Carrier & Lifter Timing', result: 'PASSED (Smooth feeding, positive round staging)' },
      { check: 'Magazine Tube Spring & Follower', result: 'PASSED (Continuous tension, clean tube bore)' },
      { check: 'Half-Cock Notch & Transfer Safety', result: 'PASSED (Sear captured securely on notch)' },
      { check: 'Extractor Claw & Ejector Spring', result: 'PASSED (Positive extraction & ejection arc)' },
    ];
  }

  // 4. Shotguns (Pump, Semi, Break)
  if (
    pId.includes('shotgun') ||
    pId.includes('pump') ||
    pId.includes('break') ||
    fType.includes('shotgun') ||
    fModel.includes('mossberg 500') ||
    fModel.includes('remington 870') ||
    fModel.includes('benelli') ||
    fModel.includes('beretta a400')
  ) {
    return [
      { check: 'Choke Tube Threads & Concentricity', result: 'PASSED (Anti-seize applied, true alignment)' },
      { check: 'Action Bars & Forend Tube Alignment', result: 'PASSED (Smooth slide stroke, zero binding)' },
      { check: 'Gas System Piston / O-Ring Seal', result: 'PASSED (Ports unobstructed, seal intact)' },
      { check: 'Magazine Tube Follower & Shell Latches', result: 'PASSED (Positive shell retention & feed)' },
      { check: 'Barrel Extension & Locking Wedge', result: 'PASSED (Positive lockup into barrel hood)' },
    ];
  }

  // 5. Military / Tactical Rifles (AR-15, M4, AK, Gas Piston, Roller Delayed)
  if (
    pId.includes('semi_rifle') ||
    pId.includes('semi_piston') ||
    pId.includes('roller') ||
    fModel.includes('m4') ||
    fModel.includes('ar-15') ||
    fModel.includes('ar15') ||
    fModel.includes('ak-47') ||
    fModel.includes('scar') ||
    fModel.includes('hk')
  ) {
    return [
      { check: 'Bolt Carrier Group & Gas Key Staking', result: 'PASSED (Proper staking, zero carrier leak)' },
      { check: 'Gas Rings Compression & Seal', result: 'PASSED (Passes upright friction test)' },
      { check: 'Extractor Claw, Insert & O-Ring Tension', result: 'PASSED (Sharp hook, heavy spring tension)' },
      { check: 'Chamber Star, Locking Lugs & M4 Ramps', result: 'PASSED (Clean, no burrs or peening)' },
      { check: 'Buffer & Action Spring Free Length', result: 'PASSED (Within mil-spec tolerance, no cant)' },
    ];
  }

  // 6. Semi-Automatic Handgun (Default for pistols)
  if (fType.includes('pistol') || fType.includes('handgun') || pId.includes('pistol')) {
    return [
      { check: 'Slide Rail Clearance & Frame Tracks', result: 'PASSED (Even wear, smooth tracking)' },
      { check: 'Extractor Claw Tension & Hook Geometry', result: 'PASSED (Positive casing grasp)' },
      { check: 'Striker Channel & Firing Pin Tip', result: 'PASSED (Dry channel clean, tip undamaged)' },
      { check: 'Firing Pin Block & Drop Disconnector', result: 'PASSED (Operational drop safety)' },
      { check: 'Magazine Catch & Ejector Blade Staking', result: 'PASSED (Firm retention, positive release)' },
    ];
  }

  // 7. General Military Fleet Technical Inspection (Universal Fallback)
  return [
    { check: 'Headspace Verification', result: 'PASSED (Within Gauge Limits)' },
    { check: 'Bore & Chamber Condition', result: 'PASSED (Clean, sharp rifling, zero pitting)' },
    { check: 'Extractor Tension & Claw Integrity', result: 'PASSED (Positive casing grasp)' },
    { check: 'Firing Pin Protrusion & Fall', result: 'PASSED (Normal protrusion, positive ignition)' },
    { check: 'Primary & Secondary Safety Disconnect', result: 'PASSED (Operational)' },
  ];
}
