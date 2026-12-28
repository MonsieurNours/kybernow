// L'instantané de l'état d'avant, qui s'efface par-dessus le nouveau.
fragment float4 bloc_instantane(Sommet s [[stage_in]],constant float4 *N [[buffer(0)]],texture2d<float> avant [[texture(0)]]){
 return float4(avant.sample(lineaire,s.position.xy/N[0].xy,level(0.)).rgb*N[8].x,N[8].y);}
