// Benchmark "c2670" written by ABC on Thu Sep 25 10:00:14 2025

module c2670 ( 
    G1, G2, G3, G4, G5, G6, G7, G8, G11, G14, G15, G16, G19, G20, G21, G22,
    G23, G24, G25, G26, G27, G28, G29, G32, G33, G34, G35, G36, G37, G40,
    G43, G44, G47, G48, G49, G50, G51, G52, G53, G54, G55, G56, G57, G60,
    G61, G62, G63, G64, G65, G66, G67, G68, G69, G72, G73, G74, G75, G76,
    G77, G78, G79, G80, G81, G82, G85, G86, G87, G88, G89, G90, G91, G92,
    G93, G94, G95, G96, G99, G100, G101, G102, G103, G104, G105, G106,
    G107, G108, G111, G112, G113, G114, G115, G116, G117, G118, G119, G120,
    G123, G124, G125, G126, G127, G128, G129, G130, G131, G132, G135, G136,
    G137, G138, G139, G140, G141, G142, \IN-G169 , \IN-G174 , \IN-G177 ,
    \IN-G178 , \IN-G179 , \IN-G180 , \IN-G181 , \IN-G182 , \IN-G183 ,
    \IN-G184 , \IN-G185 , \IN-G186 , \IN-G189 , \IN-G190 , \IN-G191 ,
    \IN-G192 , \IN-G193 , \IN-G194 , \IN-G195 , \IN-G196 , \IN-G197 ,
    \IN-G198 , \IN-G199 , \IN-G200 , \IN-G201 , \IN-G202 , \IN-G203 ,
    \IN-G204 , \IN-G205 , \IN-G206 , \IN-G207 , \IN-G208 , \IN-G209 ,
    \IN-G210 , \IN-G211 , \IN-G212 , \IN-G213 , \IN-G214 , \IN-G215 ,
    \IN-G239 , \IN-G240 , \IN-G241 , \IN-G242 , \IN-G243 , \IN-G244 ,
    \IN-G245 , \IN-G246 , \IN-G247 , \IN-G248 , \IN-G249 , \IN-G250 ,
    \IN-G251 , \IN-G252 , \IN-G253 , \IN-G254 , \IN-G255 , \IN-G256 ,
    \IN-G257 , \IN-G262 , \IN-G263 , \IN-G264 , \IN-G265 , \IN-G266 ,
    \IN-G267 , \IN-G268 , \IN-G269 , \IN-G270 , \IN-G271 , \IN-G272 ,
    \IN-G273 , \IN-G274 , \IN-G275 , \IN-G276 , \IN-G277 , \IN-G278 ,
    \IN-G279 , G452, G483, G543, G559, G567, G651, G661, G860, G868, G1083,
    G1341, G1348, G1384, G1956, G1961, G1966, G1971, G1976, G1981, G1986,
    G1991, G1996, G2066, G2067, G2072, G2078, G2084, G2090, G2096, G2100,
    G2104, G2105, G2106, G2427, G2430, G2435, G2438, G2443, G2446, G2451,
    G2454, G2474, G2678,
    G169, G174, G177, G178, G179, G180, G181, G182, G183, G184, G185, G186,
    G189, G190, G191, G192, G193, G194, G195, G196, G197, G198, G199, G200,
    G201, G202, G203, G204, G205, G206, G207, G208, G209, G210, G211, G212,
    G213, G214, G215, G239, G240, G241, G242, G243, G244, G245, G246, G247,
    G248, G249, G250, G251, G252, G253, G254, G255, G256, G257, G262, G263,
    G264, G265, G266, G267, G268, G269, G270, G271, G272, G273, G274, G275,
    G276, G277, G278, G279, G350, G335, G409, G369, G367, G411, G337, G384,
    G218, G219, G220, G221, G235, G236, G237, G238, G158, G259, G391, G173,
    G223, G234, G217, G325, G261, G319, G160, G162, G164, G166, G168, G171,
    G153, G176, G188, G299, G301, G286, G303, G288, G305, G290, G284, G321,
    G297, G280, G148, G282, G323, G156, G401, G227, G229, G311, G150, G145,
    G395, G295, G331, G397, G329, G231, G308, G225  );
  input  G1, G2, G3, G4, G5, G6, G7, G8, G11, G14, G15, G16, G19, G20,
    G21, G22, G23, G24, G25, G26, G27, G28, G29, G32, G33, G34, G35, G36,
    G37, G40, G43, G44, G47, G48, G49, G50, G51, G52, G53, G54, G55, G56,
    G57, G60, G61, G62, G63, G64, G65, G66, G67, G68, G69, G72, G73, G74,
    G75, G76, G77, G78, G79, G80, G81, G82, G85, G86, G87, G88, G89, G90,
    G91, G92, G93, G94, G95, G96, G99, G100, G101, G102, G103, G104, G105,
    G106, G107, G108, G111, G112, G113, G114, G115, G116, G117, G118, G119,
    G120, G123, G124, G125, G126, G127, G128, G129, G130, G131, G132, G135,
    G136, G137, G138, G139, G140, G141, G142, \IN-G169 , \IN-G174 ,
    \IN-G177 , \IN-G178 , \IN-G179 , \IN-G180 , \IN-G181 , \IN-G182 ,
    \IN-G183 , \IN-G184 , \IN-G185 , \IN-G186 , \IN-G189 , \IN-G190 ,
    \IN-G191 , \IN-G192 , \IN-G193 , \IN-G194 , \IN-G195 , \IN-G196 ,
    \IN-G197 , \IN-G198 , \IN-G199 , \IN-G200 , \IN-G201 , \IN-G202 ,
    \IN-G203 , \IN-G204 , \IN-G205 , \IN-G206 , \IN-G207 , \IN-G208 ,
    \IN-G209 , \IN-G210 , \IN-G211 , \IN-G212 , \IN-G213 , \IN-G214 ,
    \IN-G215 , \IN-G239 , \IN-G240 , \IN-G241 , \IN-G242 , \IN-G243 ,
    \IN-G244 , \IN-G245 , \IN-G246 , \IN-G247 , \IN-G248 , \IN-G249 ,
    \IN-G250 , \IN-G251 , \IN-G252 , \IN-G253 , \IN-G254 , \IN-G255 ,
    \IN-G256 , \IN-G257 , \IN-G262 , \IN-G263 , \IN-G264 , \IN-G265 ,
    \IN-G266 , \IN-G267 , \IN-G268 , \IN-G269 , \IN-G270 , \IN-G271 ,
    \IN-G272 , \IN-G273 , \IN-G274 , \IN-G275 , \IN-G276 , \IN-G277 ,
    \IN-G278 , \IN-G279 , G452, G483, G543, G559, G567, G651, G661, G860,
    G868, G1083, G1341, G1348, G1384, G1956, G1961, G1966, G1971, G1976,
    G1981, G1986, G1991, G1996, G2066, G2067, G2072, G2078, G2084, G2090,
    G2096, G2100, G2104, G2105, G2106, G2427, G2430, G2435, G2438, G2443,
    G2446, G2451, G2454, G2474, G2678;
  output G169, G174, G177, G178, G179, G180, G181, G182, G183, G184, G185,
    G186, G189, G190, G191, G192, G193, G194, G195, G196, G197, G198, G199,
    G200, G201, G202, G203, G204, G205, G206, G207, G208, G209, G210, G211,
    G212, G213, G214, G215, G239, G240, G241, G242, G243, G244, G245, G246,
    G247, G248, G249, G250, G251, G252, G253, G254, G255, G256, G257, G262,
    G263, G264, G265, G266, G267, G268, G269, G270, G271, G272, G273, G274,
    G275, G276, G277, G278, G279, G350, G335, G409, G369, G367, G411, G337,
    G384, G218, G219, G220, G221, G235, G236, G237, G238, G158, G259, G391,
    G173, G223, G234, G217, G325, G261, G319, G160, G162, G164, G166, G168,
    G171, G153, G176, G188, G299, G301, G286, G303, G288, G305, G290, G284,
    G321, G297, G280, G148, G282, G323, G156, G401, G227, G229, G311, G150,
    G145, G395, G295, G331, G397, G329, G231, G308, G225;
  wire new_n374, new_n375, new_n376, new_n377, new_n378, new_n387, new_n388,
    new_n389, new_n390, new_n391, new_n392, new_n393, new_n394, new_n395,
    new_n396, new_n397, new_n398, new_n399, new_n400, new_n401, new_n402,
    new_n403, new_n404, new_n405, new_n406, new_n407, new_n408, new_n409,
    new_n410, new_n411, new_n412, new_n419, new_n420, new_n423, new_n425,
    new_n426, new_n427, new_n429, new_n430, new_n431, new_n433, new_n434,
    new_n435, new_n437, new_n438, new_n441, new_n442, new_n445, new_n446,
    new_n449, new_n450, new_n451, new_n452, new_n455, new_n457, new_n458,
    new_n460, new_n461, new_n462, new_n464, new_n465, new_n467, new_n468,
    new_n470, new_n471, new_n472, new_n473, new_n474, new_n476, new_n478,
    new_n480, new_n481, new_n483, new_n484, new_n485, new_n486, new_n488,
    new_n489, new_n490, new_n491, new_n492, new_n493, new_n494, new_n495,
    new_n496, new_n498, new_n499, new_n500, new_n501, new_n502, new_n503,
    new_n505, new_n506, new_n507, new_n508, new_n509, new_n510, new_n511,
    new_n512, new_n514, new_n515, new_n516, new_n517, new_n518, new_n519,
    new_n520, new_n521, new_n522, new_n523, new_n524, new_n525, new_n526,
    new_n527, new_n528, new_n529, new_n530, new_n531, new_n532, new_n533,
    new_n534, new_n535, new_n536, new_n537, new_n538, new_n539, new_n540,
    new_n541, new_n542, new_n543, new_n544, new_n545, new_n546, new_n547,
    new_n548, new_n549, new_n550, new_n551, new_n552, new_n553, new_n554,
    new_n555, new_n556, new_n557, new_n558, new_n559, new_n560, new_n561,
    new_n562, new_n563, new_n564, new_n565, new_n566, new_n567, new_n568,
    new_n569, new_n570, new_n571, new_n574, new_n575, new_n576, new_n577,
    new_n578, new_n580, new_n581, new_n582, new_n583, new_n584, new_n585,
    new_n586, new_n587, new_n588, new_n589, new_n590, new_n592, new_n593,
    new_n594, new_n595, new_n596, new_n597, new_n598, new_n600, new_n601,
    new_n602, new_n604, new_n605, new_n606, new_n607, new_n608, new_n609,
    new_n610, new_n611, new_n612, new_n613, new_n614, new_n615, new_n616,
    new_n617, new_n618, new_n619, new_n620, new_n621, new_n622, new_n623,
    new_n624, new_n625, new_n626, new_n627, new_n628, new_n629, new_n630,
    new_n631, new_n632, new_n633, new_n634, new_n635, new_n636, new_n637,
    new_n638, new_n639, new_n640, new_n641, new_n642, new_n643, new_n644,
    new_n645, new_n646, new_n647, new_n648, new_n650;
  INV_X1    g000(.A(G8), .ZN(new_n374));
  INV_X1    g001(.A(G14), .ZN(new_n375));
  INV_X1    g002(.A(G16), .ZN(new_n376));
  INV_X1    g003(.A(G29), .ZN(new_n377));
  INV_X1    g004(.A(G40), .ZN(new_n378));
  INV_X1    g005(.A(G44), .ZN(G218));
  INV_X1    g006(.A(G57), .ZN(G237));
  INV_X1    g007(.A(G69), .ZN(G235));
  INV_X1    g008(.A(G82), .ZN(G220));
  INV_X1    g009(.A(G96), .ZN(G221));
  INV_X1    g010(.A(G108), .ZN(G238));
  INV_X1    g011(.A(G120), .ZN(G236));
  INV_X1    g012(.A(G132), .ZN(G219));
  INV_X1    g013(.A(G543), .ZN(new_n387));
  INV_X1    g014(.A(G567), .ZN(new_n388));
  INV_X1    g015(.A(G651), .ZN(new_n389));
  INV_X1    g016(.A(G860), .ZN(new_n390));
  INV_X1    g017(.A(G868), .ZN(new_n391));
  INV_X1    g018(.A(G1341), .ZN(new_n392));
  INV_X1    g019(.A(G1348), .ZN(new_n393));
  INV_X1    g020(.A(G1956), .ZN(new_n394));
  INV_X1    g021(.A(G1961), .ZN(new_n395));
  INV_X1    g022(.A(G1966), .ZN(new_n396));
  INV_X1    g023(.A(G1971), .ZN(new_n397));
  INV_X1    g024(.A(G1976), .ZN(new_n398));
  INV_X1    g025(.A(G1981), .ZN(new_n399));
  INV_X1    g026(.A(G1986), .ZN(new_n400));
  INV_X1    g027(.A(G1991), .ZN(new_n401));
  INV_X1    g028(.A(G1996), .ZN(new_n402));
  INV_X1    g029(.A(G2067), .ZN(new_n403));
  INV_X1    g030(.A(G2072), .ZN(new_n404));
  INV_X1    g031(.A(G2078), .ZN(new_n405));
  INV_X1    g032(.A(G2084), .ZN(new_n406));
  INV_X1    g033(.A(G2090), .ZN(new_n407));
  INV_X1    g034(.A(G2096), .ZN(new_n408));
  INV_X1    g035(.A(G2100), .ZN(new_n409));
  INV_X1    g036(.A(G2104), .ZN(new_n410));
  INV_X1    g037(.A(G2105), .ZN(new_n411));
  INV_X1    g038(.A(G2106), .ZN(new_n412));
  NAND4_X1  g039(.A1(G2072), .A2(G2078), .A3(G2084), .A4(G2090), .ZN(G158));
  NAND3_X1  g040(.A1(G2), .A2(G661), .A3(G15), .ZN(G259));
  AND2_X1   g041(.A1(G94), .A2(G452), .ZN(G173));
  NAND2_X1  g042(.A1(G7), .A2(G661), .ZN(G223));
  NAND3_X1  g043(.A1(G7), .A2(G661), .A3(G567), .ZN(G234));
  NAND3_X1  g044(.A1(G7), .A2(G661), .A3(G2106), .ZN(G217));
  NOR4_X1   g045(.A1(G235), .A2(G238), .A3(G237), .A4(G236), .ZN(new_n419));
  NOR4_X1   g046(.A1(G220), .A2(G221), .A3(G218), .A4(G219), .ZN(new_n420));
  NAND2_X1  g047(.A1(new_n419), .A2(new_n420), .ZN(G261));
  INV_X1    g048(.A(G261), .ZN(G325));
  OAI22_X1  g049(.A1(new_n412), .A2(new_n420), .B1(new_n388), .B2(new_n419), .ZN(new_n423));
  INV_X1    g050(.A(new_n423), .ZN(G319));
  AOI221_X1 g051(.A(new_n411), .B1(G125), .B2(new_n410), .C1(G113), .C2(G2104), .ZN(new_n425));
  AOI22_X1  g052(.A1(G101), .A2(G2104), .B1(G137), .B2(new_n410), .ZN(new_n426));
  AOI21_X1  g053(.A(new_n425), .B1(new_n411), .B2(new_n426), .ZN(new_n427));
  INV_X1    g054(.A(new_n427), .ZN(G160));
  AOI221_X1 g055(.A(new_n411), .B1(G124), .B2(new_n410), .C1(G112), .C2(G2104), .ZN(new_n429));
  AOI22_X1  g056(.A1(G100), .A2(G2104), .B1(G136), .B2(new_n410), .ZN(new_n430));
  AOI21_X1  g057(.A(new_n429), .B1(new_n411), .B2(new_n430), .ZN(new_n431));
  INV_X1    g058(.A(new_n431), .ZN(G162));
  AOI221_X1 g059(.A(new_n411), .B1(G126), .B2(new_n410), .C1(G114), .C2(G2104), .ZN(new_n433));
  AOI22_X1  g060(.A1(G102), .A2(G2104), .B1(G138), .B2(new_n410), .ZN(new_n434));
  AOI21_X1  g061(.A(new_n433), .B1(new_n411), .B2(new_n434), .ZN(new_n435));
  INV_X1    g062(.A(new_n435), .ZN(G164));
  AOI221_X1 g063(.A(new_n389), .B1(G62), .B2(new_n387), .C1(G75), .C2(G543), .ZN(new_n437));
  AOI22_X1  g064(.A1(G50), .A2(G543), .B1(G88), .B2(new_n387), .ZN(new_n438));
  AOI21_X1  g065(.A(new_n437), .B1(new_n389), .B2(new_n438), .ZN(G303));
  INV_X1    g066(.A(G303), .ZN(G166));
  AOI221_X1 g067(.A(new_n389), .B1(G63), .B2(new_n387), .C1(G76), .C2(G543), .ZN(new_n441));
  AOI22_X1  g068(.A1(G51), .A2(G543), .B1(G89), .B2(new_n387), .ZN(new_n442));
  AOI21_X1  g069(.A(new_n441), .B1(new_n389), .B2(new_n442), .ZN(G286));
  INV_X1    g070(.A(G286), .ZN(G168));
  AOI221_X1 g071(.A(new_n389), .B1(G64), .B2(new_n387), .C1(G77), .C2(G543), .ZN(new_n445));
  AOI22_X1  g072(.A1(G52), .A2(G543), .B1(G90), .B2(new_n387), .ZN(new_n446));
  AOI21_X1  g073(.A(new_n445), .B1(new_n389), .B2(new_n446), .ZN(G301));
  INV_X1    g074(.A(G301), .ZN(G171));
  AOI221_X1 g075(.A(new_n389), .B1(G56), .B2(new_n387), .C1(G68), .C2(G543), .ZN(new_n449));
  AOI22_X1  g076(.A1(G43), .A2(G543), .B1(G81), .B2(new_n387), .ZN(new_n450));
  AOI21_X1  g077(.A(new_n449), .B1(new_n389), .B2(new_n450), .ZN(new_n451));
  INV_X1    g078(.A(new_n451), .ZN(new_n452));
  NAND2_X1  g079(.A1(G860), .A2(new_n452), .ZN(G153));
  NAND4_X1  g080(.A1(G483), .A2(G661), .A3(G36), .A4(G319), .ZN(G176));
  AOI21_X1  g081(.A(new_n423), .B1(G1), .B2(G3), .ZN(new_n455));
  NAND3_X1  g082(.A1(G483), .A2(G661), .A3(new_n455), .ZN(G188));
  AOI221_X1 g083(.A(new_n389), .B1(G65), .B2(new_n387), .C1(G78), .C2(G543), .ZN(new_n457));
  AOI22_X1  g084(.A1(G53), .A2(G543), .B1(G91), .B2(new_n387), .ZN(new_n458));
  AOI21_X1  g085(.A(new_n457), .B1(new_n389), .B2(new_n458), .ZN(G299));
  AND2_X1   g086(.A1(G74), .A2(G651), .ZN(new_n460));
  AND2_X1   g087(.A1(G49), .A2(new_n389), .ZN(new_n461));
  OAI33_X1  g088(.A1(new_n387), .A2(new_n461), .A3(new_n460), .B1(G87), .B2(G543), .B3(G651), .ZN(new_n462));
  INV_X1    g089(.A(new_n462), .ZN(G288));
  OAI22_X1  g090(.A1(G48), .A2(new_n387), .B1(G86), .B2(G543), .ZN(new_n464));
  AOI221_X1 g091(.A(new_n389), .B1(G61), .B2(new_n387), .C1(G73), .C2(G543), .ZN(new_n465));
  AOI21_X1  g092(.A(new_n465), .B1(new_n389), .B2(new_n464), .ZN(G305));
  OAI22_X1  g093(.A1(G47), .A2(new_n387), .B1(G85), .B2(G543), .ZN(new_n467));
  AOI221_X1 g094(.A(new_n389), .B1(G60), .B2(new_n387), .C1(G72), .C2(G543), .ZN(new_n468));
  AOI21_X1  g095(.A(new_n468), .B1(new_n389), .B2(new_n467), .ZN(G290));
  INV_X1    g096(.A(G290), .ZN(new_n470));
  OAI22_X1  g097(.A1(G54), .A2(new_n387), .B1(G92), .B2(G543), .ZN(new_n471));
  AOI221_X1 g098(.A(new_n389), .B1(G66), .B2(new_n387), .C1(G79), .C2(G543), .ZN(new_n472));
  AOI21_X1  g099(.A(new_n472), .B1(new_n389), .B2(new_n471), .ZN(new_n473));
  INV_X1    g100(.A(new_n473), .ZN(new_n474));
  AOI22_X1  g101(.A1(new_n391), .A2(new_n474), .B1(G868), .B2(G171), .ZN(G284));
  OAI22_X1  g102(.A1(G868), .A2(G299), .B1(new_n391), .B2(G286), .ZN(new_n476));
  INV_X1    g103(.A(new_n476), .ZN(G297));
  NAND2_X1  g104(.A1(G559), .A2(new_n390), .ZN(new_n478));
  NAND2_X1  g105(.A1(new_n474), .A2(new_n478), .ZN(G148));
  NOR2_X1   g106(.A1(G559), .A2(new_n473), .ZN(new_n480));
  INV_X1    g107(.A(new_n480), .ZN(new_n481));
  OAI22_X1  g108(.A1(G868), .A2(new_n452), .B1(new_n391), .B2(new_n480), .ZN(G282));
  AOI221_X1 g109(.A(new_n411), .B1(G123), .B2(new_n410), .C1(G111), .C2(G2104), .ZN(new_n483));
  AOI22_X1  g110(.A1(G99), .A2(G2104), .B1(G135), .B2(new_n410), .ZN(new_n484));
  AOI21_X1  g111(.A(new_n483), .B1(new_n411), .B2(new_n484), .ZN(new_n485));
  INV_X1    g112(.A(new_n485), .ZN(new_n486));
  OAI221_X1 g113(.A(new_n409), .B1(G2096), .B2(new_n485), .C1(new_n408), .C2(new_n486), .ZN(G156));
  XOR2_X1   g114(.A(G2443), .B(G2446), .Z(new_n488));
  XOR2_X1   g115(.A(G2427), .B(new_n488), .Z(new_n489));
  XOR2_X1   g116(.A(G2435), .B(G2438), .Z(new_n490));
  XOR2_X1   g117(.A(new_n489), .B(new_n490), .Z(new_n491));
  AOI22_X1  g118(.A1(new_n392), .A2(new_n393), .B1(G1341), .B2(G1348), .ZN(new_n492));
  XOR2_X1   g119(.A(G2430), .B(G2451), .Z(new_n493));
  XNOR2_X1  g120(.A(G2454), .B(new_n493), .ZN(new_n494));
  XNOR2_X1  g121(.A(new_n492), .B(new_n494), .ZN(new_n495));
  XOR2_X1   g122(.A(new_n491), .B(new_n495), .Z(new_n496));
  NOR2_X1   g123(.A1(new_n375), .A2(new_n496), .ZN(G401));
  OAI22_X1  g124(.A1(new_n406), .A2(new_n407), .B1(G2084), .B2(G2090), .ZN(new_n498));
  OAI22_X1  g125(.A1(new_n404), .A2(new_n405), .B1(G2072), .B2(G2078), .ZN(new_n499));
  AOI22_X1  g126(.A1(G2096), .A2(new_n409), .B1(new_n408), .B2(G2100), .ZN(new_n500));
  XOR2_X1   g127(.A(new_n403), .B(G2678), .Z(new_n501));
  XNOR2_X1  g128(.A(new_n499), .B(new_n501), .ZN(new_n502));
  XNOR2_X1  g129(.A(new_n498), .B(new_n502), .ZN(new_n503));
  XNOR2_X1  g130(.A(new_n500), .B(new_n503), .ZN(G227));
  OAI22_X1  g131(.A1(new_n395), .A2(new_n396), .B1(G1961), .B2(G1966), .ZN(new_n505));
  XOR2_X1   g132(.A(G2474), .B(new_n505), .Z(new_n506));
  OAI22_X1  g133(.A1(new_n394), .A2(new_n397), .B1(G1956), .B2(G1971), .ZN(new_n507));
  XOR2_X1   g134(.A(G1976), .B(new_n507), .Z(new_n508));
  OAI22_X1  g135(.A1(new_n399), .A2(G1986), .B1(G1981), .B2(new_n400), .ZN(new_n509));
  OAI22_X1  g136(.A1(G1991), .A2(G1996), .B1(new_n401), .B2(new_n402), .ZN(new_n510));
  XOR2_X1   g137(.A(new_n508), .B(new_n509), .Z(new_n511));
  XNOR2_X1  g138(.A(new_n506), .B(new_n510), .ZN(new_n512));
  XNOR2_X1  g139(.A(new_n511), .B(new_n512), .ZN(G229));
  OAI22_X1  g140(.A1(new_n377), .A2(new_n431), .B1(G29), .B2(G35), .ZN(new_n514));
  AOI221_X1 g141(.A(new_n411), .B1(G119), .B2(new_n410), .C1(G107), .C2(G2104), .ZN(new_n515));
  AOI22_X1  g142(.A1(G95), .A2(G2104), .B1(G131), .B2(new_n410), .ZN(new_n516));
  AOI21_X1  g143(.A(new_n515), .B1(new_n411), .B2(new_n516), .ZN(new_n517));
  INV_X1    g144(.A(new_n517), .ZN(new_n518));
  OAI22_X1  g145(.A1(new_n377), .A2(new_n517), .B1(G25), .B2(G29), .ZN(new_n519));
  OAI22_X1  g146(.A1(new_n376), .A2(G305), .B1(G6), .B2(G16), .ZN(new_n520));
  OAI222_X1 g147(.A1(new_n401), .A2(new_n519), .B1(new_n399), .B2(new_n520), .C1(new_n407), .C2(new_n514), .ZN(new_n521));
  OAI22_X1  g148(.A1(new_n376), .A2(new_n451), .B1(G16), .B2(G19), .ZN(new_n522));
  INV_X1    g149(.A(new_n522), .ZN(new_n523));
  AOI221_X1 g150(.A(new_n411), .B1(G128), .B2(new_n410), .C1(G116), .C2(G2104), .ZN(new_n524));
  AOI22_X1  g151(.A1(G104), .A2(G2104), .B1(G140), .B2(new_n410), .ZN(new_n525));
  AOI21_X1  g152(.A(new_n524), .B1(new_n411), .B2(new_n525), .ZN(new_n526));
  INV_X1    g153(.A(new_n526), .ZN(new_n527));
  OAI22_X1  g154(.A1(new_n377), .A2(new_n526), .B1(G26), .B2(G29), .ZN(new_n528));
  INV_X1    g155(.A(new_n528), .ZN(new_n529));
  AOI22_X1  g156(.A1(G2067), .A2(new_n529), .B1(new_n401), .B2(new_n519), .ZN(new_n530));
  OAI221_X1 g157(.A(new_n530), .B1(G1341), .B2(new_n523), .C1(new_n392), .C2(new_n522), .ZN(new_n531));
  OAI22_X1  g158(.A1(new_n376), .A2(G303), .B1(G16), .B2(G22), .ZN(new_n532));
  INV_X1    g159(.A(new_n532), .ZN(new_n533));
  OAI22_X1  g160(.A1(new_n377), .A2(new_n427), .B1(G29), .B2(G34), .ZN(new_n534));
  INV_X1    g161(.A(new_n534), .ZN(new_n535));
  OAI22_X1  g162(.A1(new_n376), .A2(G286), .B1(G16), .B2(G21), .ZN(new_n536));
  INV_X1    g163(.A(new_n536), .ZN(new_n537));
  AOI221_X1 g164(.A(new_n411), .B1(G127), .B2(new_n410), .C1(G115), .C2(G2104), .ZN(new_n538));
  AOI22_X1  g165(.A1(G103), .A2(G2104), .B1(G139), .B2(new_n410), .ZN(new_n539));
  AOI21_X1  g166(.A(new_n538), .B1(new_n411), .B2(new_n539), .ZN(new_n540));
  OAI22_X1  g167(.A1(new_n377), .A2(new_n540), .B1(G29), .B2(G33), .ZN(new_n541));
  AOI22_X1  g168(.A1(G1966), .A2(new_n537), .B1(new_n404), .B2(new_n541), .ZN(new_n542));
  OAI221_X1 g169(.A(new_n542), .B1(G1971), .B2(new_n533), .C1(G2084), .C2(new_n535), .ZN(new_n543));
  OR3_X1    g170(.A1(new_n531), .A2(new_n543), .A3(new_n521), .ZN(new_n544));
  OAI22_X1  g171(.A1(new_n376), .A2(G299), .B1(G16), .B2(G20), .ZN(new_n545));
  XNOR2_X1  g172(.A(G1956), .B(new_n545), .ZN(new_n546));
  OAI21_X1  g173(.A(G11), .B1(G28), .B2(G29), .ZN(new_n547));
  AOI221_X1 g174(.A(new_n547), .B1(G29), .B2(new_n486), .C1(new_n407), .C2(new_n514), .ZN(new_n548));
  OAI22_X1  g175(.A1(new_n376), .A2(G288), .B1(G16), .B2(G23), .ZN(new_n549));
  AOI22_X1  g176(.A1(new_n398), .A2(new_n549), .B1(G2084), .B2(new_n535), .ZN(new_n550));
  NAND3_X1  g177(.A1(new_n548), .A2(new_n550), .A3(new_n546), .ZN(new_n551));
  OAI22_X1  g178(.A1(new_n376), .A2(new_n473), .B1(G4), .B2(G16), .ZN(new_n552));
  AOI221_X1 g179(.A(new_n411), .B1(G129), .B2(new_n410), .C1(G117), .C2(G2104), .ZN(new_n553));
  AOI22_X1  g180(.A1(G105), .A2(G2104), .B1(G141), .B2(new_n410), .ZN(new_n554));
  AOI21_X1  g181(.A(new_n553), .B1(new_n411), .B2(new_n554), .ZN(new_n555));
  INV_X1    g182(.A(new_n555), .ZN(new_n556));
  OAI22_X1  g183(.A1(new_n377), .A2(new_n555), .B1(G29), .B2(G32), .ZN(new_n557));
  AOI22_X1  g184(.A1(G1971), .A2(new_n533), .B1(new_n393), .B2(new_n552), .ZN(new_n558));
  OAI221_X1 g185(.A(new_n558), .B1(new_n393), .B2(new_n552), .C1(new_n402), .C2(new_n557), .ZN(new_n559));
  AOI22_X1  g186(.A1(new_n399), .A2(new_n520), .B1(new_n403), .B2(new_n528), .ZN(new_n560));
  OAI22_X1  g187(.A1(new_n376), .A2(G290), .B1(G16), .B2(G24), .ZN(new_n561));
  INV_X1    g188(.A(new_n561), .ZN(new_n562));
  OAI221_X1 g189(.A(new_n560), .B1(new_n400), .B2(new_n561), .C1(new_n404), .C2(new_n541), .ZN(new_n563));
  OAI22_X1  g190(.A1(new_n376), .A2(G301), .B1(G5), .B2(G16), .ZN(new_n564));
  INV_X1    g191(.A(new_n564), .ZN(new_n565));
  AOI22_X1  g192(.A1(new_n396), .A2(new_n536), .B1(new_n402), .B2(new_n557), .ZN(new_n566));
  OAI221_X1 g193(.A(new_n566), .B1(G1961), .B2(new_n565), .C1(new_n398), .C2(new_n549), .ZN(new_n567));
  OAI22_X1  g194(.A1(new_n377), .A2(new_n435), .B1(G27), .B2(G29), .ZN(new_n568));
  AOI22_X1  g195(.A1(new_n405), .A2(new_n568), .B1(G1961), .B2(new_n565), .ZN(new_n569));
  OAI221_X1 g196(.A(new_n569), .B1(G1986), .B2(new_n562), .C1(new_n405), .C2(new_n568), .ZN(new_n570));
  OR4_X1    g197(.A1(new_n559), .A2(new_n563), .A3(new_n567), .A4(new_n570), .ZN(new_n571));
  NOR3_X1   g198(.A1(new_n551), .A2(new_n571), .A3(new_n544), .ZN(G311));
  INV_X1    g199(.A(G311), .ZN(G150));
  OAI21_X1  g200(.A(G153), .B1(new_n473), .B2(new_n478), .ZN(new_n574));
  OAI221_X1 g201(.A(G651), .B1(G67), .B2(G543), .C1(G80), .C2(new_n387), .ZN(new_n575));
  OAI221_X1 g202(.A(new_n389), .B1(G93), .B2(G543), .C1(G55), .C2(new_n387), .ZN(new_n576));
  AND2_X1   g203(.A1(new_n575), .A2(new_n576), .ZN(new_n577));
  XOR2_X1   g204(.A(new_n452), .B(new_n577), .Z(new_n578));
  XNOR2_X1  g205(.A(new_n574), .B(new_n578), .ZN(G145));
  OAI221_X1 g206(.A(G2105), .B1(G130), .B2(G2104), .C1(G118), .C2(new_n410), .ZN(new_n580));
  OAI221_X1 g207(.A(new_n411), .B1(G142), .B2(G2104), .C1(G106), .C2(new_n410), .ZN(new_n581));
  AND2_X1   g208(.A1(new_n580), .A2(new_n581), .ZN(new_n582));
  OAI22_X1  g209(.A1(new_n526), .A2(new_n555), .B1(new_n527), .B2(new_n556), .ZN(new_n583));
  OAI22_X1  g210(.A1(G164), .A2(new_n517), .B1(new_n435), .B2(new_n518), .ZN(new_n584));
  XNOR2_X1  g211(.A(new_n540), .B(new_n584), .ZN(new_n585));
  XNOR2_X1  g212(.A(new_n582), .B(new_n585), .ZN(new_n586));
  XOR2_X1   g213(.A(new_n583), .B(new_n586), .Z(new_n587));
  OAI22_X1  g214(.A1(G160), .A2(new_n431), .B1(new_n427), .B2(G162), .ZN(new_n588));
  XOR2_X1   g215(.A(new_n485), .B(new_n588), .Z(new_n589));
  NOR2_X1   g216(.A1(new_n587), .A2(new_n589), .ZN(new_n590));
  AOI211_X1 g217(.A(G37), .B(new_n590), .C1(new_n587), .C2(new_n589), .ZN(G395));
  XOR2_X1   g218(.A(G299), .B(new_n578), .Z(new_n592));
  XOR2_X1   g219(.A(new_n474), .B(new_n592), .Z(new_n593));
  OAI22_X1  g220(.A1(new_n480), .A2(new_n593), .B1(new_n481), .B2(new_n592), .ZN(new_n594));
  XNOR2_X1  g221(.A(G303), .B(G305), .ZN(new_n595));
  AOI22_X1  g222(.A1(new_n462), .A2(G290), .B1(G288), .B2(new_n470), .ZN(new_n596));
  XOR2_X1   g223(.A(new_n595), .B(new_n596), .Z(new_n597));
  XOR2_X1   g224(.A(new_n594), .B(new_n597), .Z(new_n598));
  OAI22_X1  g225(.A1(new_n391), .A2(new_n598), .B1(G868), .B2(new_n577), .ZN(G295));
  OAI22_X1  g226(.A1(G168), .A2(G171), .B1(G286), .B2(G301), .ZN(new_n600));
  XOR2_X1   g227(.A(new_n597), .B(new_n600), .Z(new_n601));
  XOR2_X1   g228(.A(new_n593), .B(new_n601), .Z(new_n602));
  NOR2_X1   g229(.A1(G37), .A2(new_n602), .ZN(G397));
  OAI211_X1 g230(.A(G40), .B(G160), .C1(G1384), .C2(G164), .ZN(new_n604));
  OR3_X1    g231(.A1(new_n526), .A2(new_n604), .A3(G2067), .ZN(new_n605));
  NOR3_X1   g232(.A1(new_n403), .A2(new_n604), .A3(new_n527), .ZN(new_n606));
  NOR3_X1   g233(.A1(new_n555), .A2(new_n604), .A3(G1996), .ZN(new_n607));
  OAI33_X1  g234(.A1(G1986), .A2(G290), .A3(new_n604), .B1(G1991), .B2(new_n517), .B3(new_n604), .ZN(new_n608));
  AOI22_X1  g235(.A1(G1991), .A2(new_n517), .B1(G1996), .B2(new_n555), .ZN(new_n609));
  NOR3_X1   g236(.A1(new_n402), .A2(new_n604), .A3(new_n556), .ZN(new_n610));
  AOI21_X1  g237(.A(new_n607), .B1(new_n608), .B2(new_n609), .ZN(new_n611));
  NOR4_X1   g238(.A1(G1384), .A2(G164), .A3(new_n378), .A4(new_n427), .ZN(new_n612));
  INV_X1    g239(.A(new_n612), .ZN(new_n613));
  OAI221_X1 g240(.A(G8), .B1(new_n407), .B2(new_n613), .C1(new_n397), .C2(new_n612), .ZN(new_n614));
  NOR2_X1   g241(.A1(G303), .A2(new_n614), .ZN(new_n615));
  INV_X1    g242(.A(new_n615), .ZN(new_n616));
  NOR2_X1   g243(.A1(new_n374), .A2(G166), .ZN(new_n617));
  AOI21_X1  g244(.A(new_n615), .B1(new_n614), .B2(new_n617), .ZN(new_n618));
  OAI221_X1 g245(.A(G8), .B1(new_n406), .B2(new_n613), .C1(new_n396), .C2(new_n612), .ZN(new_n619));
  NOR2_X1   g246(.A1(G286), .A2(new_n619), .ZN(new_n620));
  OAI22_X1  g247(.A1(G1976), .A2(G288), .B1(G1981), .B2(G305), .ZN(new_n621));
  NAND2_X1  g248(.A1(G1981), .A2(G305), .ZN(new_n622));
  OAI21_X1  g249(.A(new_n622), .B1(new_n398), .B2(new_n462), .ZN(new_n623));
  OAI211_X1 g250(.A(G8), .B(new_n613), .C1(new_n621), .C2(new_n623), .ZN(new_n624));
  INV_X1    g251(.A(new_n624), .ZN(new_n625));
  NAND3_X1  g252(.A1(new_n620), .A2(new_n624), .A3(new_n618), .ZN(new_n626));
  NAND4_X1  g253(.A1(G8), .A2(new_n613), .A3(new_n621), .A4(new_n622), .ZN(new_n627));
  OAI211_X1 g254(.A(new_n627), .B(new_n626), .C1(new_n616), .C2(new_n625), .ZN(new_n628));
  OAI22_X1  g255(.A1(new_n405), .A2(new_n613), .B1(new_n395), .B2(new_n612), .ZN(new_n629));
  NOR3_X1   g256(.A1(G301), .A2(new_n629), .A3(new_n625), .ZN(new_n630));
  OAI22_X1  g257(.A1(new_n403), .A2(new_n613), .B1(new_n393), .B2(new_n612), .ZN(new_n631));
  INV_X1    g258(.A(new_n631), .ZN(new_n632));
  AOI21_X1  g259(.A(new_n451), .B1(G1996), .B2(new_n612), .ZN(new_n633));
  OAI221_X1 g260(.A(new_n633), .B1(new_n474), .B2(new_n632), .C1(new_n392), .C2(new_n612), .ZN(new_n634));
  OAI22_X1  g261(.A1(new_n404), .A2(new_n613), .B1(new_n394), .B2(new_n612), .ZN(new_n635));
  OAI221_X1 g262(.A(new_n634), .B1(G299), .B2(new_n635), .C1(new_n473), .C2(new_n631), .ZN(new_n636));
  INV_X1    g263(.A(new_n636), .ZN(new_n637));
  AND2_X1   g264(.A1(G299), .A2(new_n635), .ZN(new_n638));
  AND2_X1   g265(.A1(G301), .A2(new_n629), .ZN(new_n639));
  NOR4_X1   g266(.A1(new_n625), .A2(new_n639), .A3(new_n638), .A4(new_n637), .ZN(new_n640));
  NOR2_X1   g267(.A1(new_n374), .A2(G168), .ZN(new_n641));
  AOI21_X1  g268(.A(new_n620), .B1(new_n619), .B2(new_n641), .ZN(new_n642));
  OAI211_X1 g269(.A(new_n618), .B(new_n642), .C1(new_n630), .C2(new_n640), .ZN(new_n643));
  INV_X1    g270(.A(new_n643), .ZN(new_n644));
  NOR2_X1   g271(.A1(new_n628), .A2(new_n644), .ZN(new_n645));
  OR2_X1    g272(.A1(new_n606), .A2(new_n607), .ZN(new_n646));
  OAI33_X1  g273(.A1(new_n400), .A2(new_n470), .A3(new_n604), .B1(new_n401), .B2(new_n518), .B3(new_n604), .ZN(new_n647));
  OR4_X1    g274(.A1(new_n608), .A2(new_n647), .A3(new_n610), .A4(new_n646), .ZN(new_n648));
  OAI221_X1 g275(.A(new_n605), .B1(new_n606), .B2(new_n611), .C1(new_n645), .C2(new_n648), .ZN(G329));
  OR4_X1    g276(.A1(new_n423), .A2(G227), .A3(G401), .A4(G229), .ZN(new_n650));
  NOR3_X1   g277(.A1(G397), .A2(new_n650), .A3(G395), .ZN(G308));
  INV_X1    g278(.A(G308), .ZN(G225));
  assign    G231 = 1'b0;
  BUF_X1    g279(.A(\IN-G169 ), .Z(G169));
  BUF_X1    g280(.A(\IN-G174 ), .Z(G174));
  BUF_X1    g281(.A(\IN-G177 ), .Z(G177));
  BUF_X1    g282(.A(\IN-G178 ), .Z(G178));
  BUF_X1    g283(.A(\IN-G179 ), .Z(G179));
  BUF_X1    g284(.A(\IN-G180 ), .Z(G180));
  BUF_X1    g285(.A(\IN-G181 ), .Z(G181));
  BUF_X1    g286(.A(\IN-G182 ), .Z(G182));
  BUF_X1    g287(.A(\IN-G183 ), .Z(G183));
  BUF_X1    g288(.A(\IN-G184 ), .Z(G184));
  BUF_X1    g289(.A(\IN-G185 ), .Z(G185));
  BUF_X1    g290(.A(\IN-G186 ), .Z(G186));
  BUF_X1    g291(.A(\IN-G189 ), .Z(G189));
  BUF_X1    g292(.A(\IN-G190 ), .Z(G190));
  BUF_X1    g293(.A(\IN-G191 ), .Z(G191));
  BUF_X1    g294(.A(\IN-G192 ), .Z(G192));
  BUF_X1    g295(.A(\IN-G193 ), .Z(G193));
  BUF_X1    g296(.A(\IN-G194 ), .Z(G194));
  BUF_X1    g297(.A(\IN-G195 ), .Z(G195));
  BUF_X1    g298(.A(\IN-G196 ), .Z(G196));
  BUF_X1    g299(.A(\IN-G197 ), .Z(G197));
  BUF_X1    g300(.A(\IN-G198 ), .Z(G198));
  BUF_X1    g301(.A(\IN-G199 ), .Z(G199));
  BUF_X1    g302(.A(\IN-G200 ), .Z(G200));
  BUF_X1    g303(.A(\IN-G201 ), .Z(G201));
  BUF_X1    g304(.A(\IN-G202 ), .Z(G202));
  BUF_X1    g305(.A(\IN-G203 ), .Z(G203));
  BUF_X1    g306(.A(\IN-G204 ), .Z(G204));
  BUF_X1    g307(.A(\IN-G205 ), .Z(G205));
  BUF_X1    g308(.A(\IN-G206 ), .Z(G206));
  BUF_X1    g309(.A(\IN-G207 ), .Z(G207));
  BUF_X1    g310(.A(\IN-G208 ), .Z(G208));
  BUF_X1    g311(.A(\IN-G209 ), .Z(G209));
  BUF_X1    g312(.A(\IN-G210 ), .Z(G210));
  BUF_X1    g313(.A(\IN-G211 ), .Z(G211));
  BUF_X1    g314(.A(\IN-G212 ), .Z(G212));
  BUF_X1    g315(.A(\IN-G213 ), .Z(G213));
  BUF_X1    g316(.A(\IN-G214 ), .Z(G214));
  BUF_X1    g317(.A(\IN-G215 ), .Z(G215));
  BUF_X1    g318(.A(\IN-G239 ), .Z(G239));
  BUF_X1    g319(.A(\IN-G240 ), .Z(G240));
  BUF_X1    g320(.A(\IN-G241 ), .Z(G241));
  BUF_X1    g321(.A(\IN-G242 ), .Z(G242));
  BUF_X1    g322(.A(\IN-G243 ), .Z(G243));
  BUF_X1    g323(.A(\IN-G244 ), .Z(G244));
  BUF_X1    g324(.A(\IN-G245 ), .Z(G245));
  BUF_X1    g325(.A(\IN-G246 ), .Z(G246));
  BUF_X1    g326(.A(\IN-G247 ), .Z(G247));
  BUF_X1    g327(.A(\IN-G248 ), .Z(G248));
  BUF_X1    g328(.A(\IN-G249 ), .Z(G249));
  BUF_X1    g329(.A(\IN-G250 ), .Z(G250));
  BUF_X1    g330(.A(\IN-G251 ), .Z(G251));
  BUF_X1    g331(.A(\IN-G252 ), .Z(G252));
  BUF_X1    g332(.A(\IN-G253 ), .Z(G253));
  BUF_X1    g333(.A(\IN-G254 ), .Z(G254));
  BUF_X1    g334(.A(\IN-G255 ), .Z(G255));
  BUF_X1    g335(.A(\IN-G256 ), .Z(G256));
  BUF_X1    g336(.A(\IN-G257 ), .Z(G257));
  BUF_X1    g337(.A(\IN-G262 ), .Z(G262));
  BUF_X1    g338(.A(\IN-G263 ), .Z(G263));
  BUF_X1    g339(.A(\IN-G264 ), .Z(G264));
  BUF_X1    g340(.A(\IN-G265 ), .Z(G265));
  BUF_X1    g341(.A(\IN-G266 ), .Z(G266));
  BUF_X1    g342(.A(\IN-G267 ), .Z(G267));
  BUF_X1    g343(.A(\IN-G268 ), .Z(G268));
  BUF_X1    g344(.A(\IN-G269 ), .Z(G269));
  BUF_X1    g345(.A(\IN-G270 ), .Z(G270));
  BUF_X1    g346(.A(\IN-G271 ), .Z(G271));
  BUF_X1    g347(.A(\IN-G272 ), .Z(G272));
  BUF_X1    g348(.A(\IN-G273 ), .Z(G273));
  BUF_X1    g349(.A(\IN-G274 ), .Z(G274));
  BUF_X1    g350(.A(\IN-G275 ), .Z(G275));
  BUF_X1    g351(.A(\IN-G276 ), .Z(G276));
  BUF_X1    g352(.A(\IN-G277 ), .Z(G277));
  BUF_X1    g353(.A(\IN-G278 ), .Z(G278));
  BUF_X1    g354(.A(\IN-G279 ), .Z(G279));
  BUF_X1    g355(.A(G452), .Z(G350));
  BUF_X1    g356(.A(G452), .Z(G335));
  BUF_X1    g357(.A(G452), .Z(G409));
  BUF_X1    g358(.A(G1083), .Z(G369));
  BUF_X1    g359(.A(G1083), .Z(G367));
  BUF_X1    g360(.A(G2066), .Z(G411));
  BUF_X1    g361(.A(G2066), .Z(G337));
  BUF_X1    g362(.A(G2066), .Z(G384));
  BUF_X1    g363(.A(G452), .Z(G391));
  BUF_X1    g364(.A(G284), .Z(G321));
  BUF_X1    g365(.A(G297), .Z(G280));
  BUF_X1    g366(.A(G282), .Z(G323));
  BUF_X1    g367(.A(G295), .Z(G331));
endmodule


