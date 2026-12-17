#!/usr/bin/env bash
# REC-G-21 : résumé (règle figée) puis complément, sur tous les décomptes.
set -u
W=${TRAVAIL:?definir TRAVAIL}; R=$W/rangees
/usr/bin/time -f "%e_s_%M_Kio" -o $R/resume.time python3 -I $R/scripts/r_resume.py $R/runs $W/purete/runs $R/resume; echo "resume code $?" > $R/final.done
/usr/bin/time -f "%e_s_%M_Kio" -o $R/complement.time python3 -I $R/scripts/r_complement.py $R/runs $W/purete/runs $R/complement GC-E3:c2:2 GC-E3:c2:3 GA-E3:c2:3 GC-E1:c2:2 F-r3:c2:3; echo "complement code $?" >> $R/final.done
echo FIN >> $R/final.done
