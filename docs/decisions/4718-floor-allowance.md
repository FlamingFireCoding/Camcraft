## #4718 - Separate floor stock for 2D milling

Add signed floor stock to 2D Pocket, 2D Contour and Face. Add it to the
resolved bottom or cut height before the existing level, region and
safety checks. Keep the nominal height in the operation and setup sheet.
The setup sheet names the floor stock separately. The radial allowance
keeps its existing meaning.

Changing the stored bottom would lose the authored height reference.
Shifting the generated path alone would leave earlier checks at the
wrong depth. Keeping the default at zero preserves existing paths and
stamps. A future change to this rule would need to review the protected
floor checks and the path stamps again.
