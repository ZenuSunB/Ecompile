// Benchmark "c880" written by ABC on Thu Sep 25 10:00:14 2025

module c880 ( 
    G1gat, G8gat, G13gat, G17gat, G26gat, G29gat, G36gat, G42gat, G51gat,
    G55gat, G59gat, G68gat, G72gat, G73gat, G74gat, G75gat, G80gat, G85gat,
    G86gat, G87gat, G88gat, G89gat, G90gat, G91gat, G96gat, G101gat,
    G106gat, G111gat, G116gat, G121gat, G126gat, G130gat, G135gat, G138gat,
    G143gat, G146gat, G149gat, G152gat, G153gat, G156gat, G159gat, G165gat,
    G171gat, G177gat, G183gat, G189gat, G195gat, G201gat, G207gat, G210gat,
    G219gat, G228gat, G237gat, G246gat, G255gat, G259gat, G260gat, G261gat,
    G267gat, G268gat,
    G388gat, G389gat, G390gat, G391gat, G418gat, G419gat, G420gat, G421gat,
    G422gat, G423gat, G446gat, G447gat, G448gat, G449gat, G450gat, G767gat,
    G768gat, G850gat, G863gat, G864gat, G865gat, G866gat, G874gat, G878gat,
    G879gat, G880gat  );
  input  G1gat, G8gat, G13gat, G17gat, G26gat, G29gat, G36gat, G42gat,
    G51gat, G55gat, G59gat, G68gat, G72gat, G73gat, G74gat, G75gat, G80gat,
    G85gat, G86gat, G87gat, G88gat, G89gat, G90gat, G91gat, G96gat,
    G101gat, G106gat, G111gat, G116gat, G121gat, G126gat, G130gat, G135gat,
    G138gat, G143gat, G146gat, G149gat, G152gat, G153gat, G156gat, G159gat,
    G165gat, G171gat, G177gat, G183gat, G189gat, G195gat, G201gat, G207gat,
    G210gat, G219gat, G228gat, G237gat, G246gat, G255gat, G259gat, G260gat,
    G261gat, G267gat, G268gat;
  output G388gat, G389gat, G390gat, G391gat, G418gat, G419gat, G420gat,
    G421gat, G422gat, G423gat, G446gat, G447gat, G448gat, G449gat, G450gat,
    G767gat, G768gat, G850gat, G863gat, G864gat, G865gat, G866gat, G874gat,
    G878gat, G879gat, G880gat;
  wire new_n87, new_n88, new_n89, new_n90, new_n91, new_n92, new_n93,
    new_n94, new_n95, new_n96, new_n97, new_n98, new_n99, new_n100,
    new_n101, new_n102, new_n103, new_n104, new_n105, new_n106, new_n107,
    new_n108, new_n109, new_n110, new_n111, new_n112, new_n113, new_n114,
    new_n115, new_n116, new_n117, new_n122, new_n124, new_n125, new_n127,
    new_n131, new_n134, new_n136, new_n138, new_n140, new_n142, new_n143,
    new_n144, new_n145, new_n146, new_n147, new_n148, new_n149, new_n151,
    new_n152, new_n153, new_n154, new_n155, new_n156, new_n157, new_n158,
    new_n160, new_n161, new_n162, new_n163, new_n164, new_n165, new_n166,
    new_n167, new_n168, new_n169, new_n170, new_n171, new_n172, new_n173,
    new_n174, new_n175, new_n176, new_n177, new_n178, new_n179, new_n180,
    new_n181, new_n182, new_n184, new_n185, new_n186, new_n187, new_n188,
    new_n189, new_n190, new_n191, new_n192, new_n193, new_n194, new_n195,
    new_n196, new_n197, new_n198, new_n199, new_n200, new_n201, new_n202,
    new_n203, new_n204, new_n205, new_n206, new_n208, new_n209, new_n210,
    new_n211, new_n212, new_n213, new_n214, new_n215, new_n217, new_n218,
    new_n219, new_n220, new_n221, new_n222, new_n224, new_n225, new_n226,
    new_n227, new_n228, new_n229, new_n230, new_n231, new_n232, new_n233,
    new_n234, new_n235, new_n236, new_n237, new_n238, new_n239, new_n240,
    new_n241, new_n242, new_n243, new_n244, new_n245, new_n246, new_n247,
    new_n248, new_n249, new_n250, new_n252, new_n253, new_n254, new_n255,
    new_n257, new_n258, new_n259, new_n260, new_n261, new_n263, new_n264,
    new_n265, new_n266, new_n267, new_n268, new_n269, new_n271, new_n272,
    new_n273, new_n274, new_n275, new_n276, new_n277;
  INV_X1    g000(.A(G13gat), .ZN(new_n87));
  INV_X1    g001(.A(G17gat), .ZN(new_n88));
  INV_X1    g002(.A(G29gat), .ZN(new_n89));
  INV_X1    g003(.A(G42gat), .ZN(new_n90));
  INV_X1    g004(.A(G51gat), .ZN(new_n91));
  INV_X1    g005(.A(G55gat), .ZN(new_n92));
  INV_X1    g006(.A(G59gat), .ZN(new_n93));
  INV_X1    g007(.A(G68gat), .ZN(new_n94));
  INV_X1    g008(.A(G91gat), .ZN(new_n95));
  INV_X1    g009(.A(G96gat), .ZN(new_n96));
  INV_X1    g010(.A(G106gat), .ZN(new_n97));
  INV_X1    g011(.A(G138gat), .ZN(new_n98));
  INV_X1    g012(.A(G143gat), .ZN(new_n99));
  INV_X1    g013(.A(G146gat), .ZN(new_n100));
  INV_X1    g014(.A(G149gat), .ZN(new_n101));
  INV_X1    g015(.A(G153gat), .ZN(new_n102));
  INV_X1    g016(.A(G156gat), .ZN(new_n103));
  INV_X1    g017(.A(G159gat), .ZN(new_n104));
  INV_X1    g018(.A(G165gat), .ZN(new_n105));
  INV_X1    g019(.A(G171gat), .ZN(new_n106));
  INV_X1    g020(.A(G177gat), .ZN(new_n107));
  INV_X1    g021(.A(G183gat), .ZN(new_n108));
  INV_X1    g022(.A(G189gat), .ZN(new_n109));
  INV_X1    g023(.A(G195gat), .ZN(new_n110));
  INV_X1    g024(.A(G201gat), .ZN(new_n111));
  INV_X1    g025(.A(G210gat), .ZN(new_n112));
  INV_X1    g026(.A(G219gat), .ZN(new_n113));
  INV_X1    g027(.A(G228gat), .ZN(new_n114));
  INV_X1    g028(.A(G237gat), .ZN(new_n115));
  INV_X1    g029(.A(G246gat), .ZN(new_n116));
  INV_X1    g030(.A(G261gat), .ZN(new_n117));
  AND3_X1   g031(.A1(G29gat), .A2(G75gat), .A3(G42gat), .ZN(G388gat));
  AND3_X1   g032(.A1(G29gat), .A2(G36gat), .A3(G80gat), .ZN(G389gat));
  AND3_X1   g033(.A1(G29gat), .A2(G36gat), .A3(G42gat), .ZN(G390gat));
  AND2_X1   g034(.A1(G85gat), .A2(G86gat), .ZN(G391gat));
  NAND2_X1  g035(.A1(G1gat), .A2(G8gat), .ZN(new_n122));
  NOR3_X1   g036(.A1(new_n87), .A2(new_n88), .A3(new_n122), .ZN(G418gat));
  NAND4_X1  g037(.A1(G13gat), .A2(G17gat), .A3(G1gat), .A4(G26gat), .ZN(new_n124));
  INV_X1    g038(.A(new_n124), .ZN(new_n125));
  OR2_X1    g039(.A1(G390gat), .A2(new_n124), .ZN(G419gat));
  NAND2_X1  g040(.A1(G59gat), .A2(G75gat), .ZN(new_n127));
  NAND3_X1  g041(.A1(G59gat), .A2(G75gat), .A3(G80gat), .ZN(G420gat));
  NAND3_X1  g042(.A1(G36gat), .A2(G59gat), .A3(G80gat), .ZN(G421gat));
  NAND3_X1  g043(.A1(G36gat), .A2(G59gat), .A3(G42gat), .ZN(G422gat));
  OAI21_X1  g044(.A(G90gat), .B1(G87gat), .B2(G88gat), .ZN(new_n131));
  INV_X1    g045(.A(new_n131), .ZN(G423gat));
  NAND2_X1  g046(.A1(G390gat), .A2(new_n125), .ZN(G446gat));
  NAND3_X1  g047(.A1(G1gat), .A2(G26gat), .A3(G51gat), .ZN(new_n134));
  INV_X1    g048(.A(new_n134), .ZN(G447gat));
  NAND4_X1  g049(.A1(G1gat), .A2(G8gat), .A3(G13gat), .A4(G55gat), .ZN(new_n136));
  NOR3_X1   g050(.A1(new_n89), .A2(new_n136), .A3(new_n94), .ZN(G448gat));
  NOR3_X1   g051(.A1(new_n93), .A2(new_n136), .A3(new_n94), .ZN(new_n138));
  AND2_X1   g052(.A1(G74gat), .A2(new_n138), .ZN(G449gat));
  OAI21_X1  g053(.A(G89gat), .B1(G87gat), .B2(G88gat), .ZN(new_n140));
  INV_X1    g054(.A(new_n140), .ZN(G450gat));
  XNOR2_X1  g055(.A(G101gat), .B(G106gat), .ZN(new_n142));
  XOR2_X1   g056(.A(G121gat), .B(G126gat), .Z(new_n143));
  XNOR2_X1  g057(.A(G111gat), .B(G116gat), .ZN(new_n144));
  XOR2_X1   g058(.A(G135gat), .B(new_n144), .Z(new_n145));
  OAI22_X1  g059(.A1(new_n95), .A2(new_n96), .B1(G91gat), .B2(G96gat), .ZN(new_n146));
  XNOR2_X1  g060(.A(G130gat), .B(new_n146), .ZN(new_n147));
  XOR2_X1   g061(.A(new_n143), .B(new_n147), .Z(new_n148));
  XOR2_X1   g062(.A(new_n142), .B(new_n145), .Z(new_n149));
  XOR2_X1   g063(.A(new_n148), .B(new_n149), .Z(G767gat));
  OAI22_X1  g064(.A1(new_n110), .A2(new_n111), .B1(G195gat), .B2(G201gat), .ZN(new_n151));
  OAI22_X1  g065(.A1(G159gat), .A2(G165gat), .B1(new_n104), .B2(new_n105), .ZN(new_n152));
  OAI22_X1  g066(.A1(new_n106), .A2(new_n107), .B1(G171gat), .B2(G177gat), .ZN(new_n153));
  OAI22_X1  g067(.A1(new_n108), .A2(new_n109), .B1(G183gat), .B2(G189gat), .ZN(new_n154));
  XNOR2_X1  g068(.A(G207gat), .B(new_n154), .ZN(new_n155));
  XNOR2_X1  g069(.A(G130gat), .B(new_n152), .ZN(new_n156));
  XNOR2_X1  g070(.A(new_n151), .B(new_n153), .ZN(new_n157));
  XOR2_X1   g071(.A(new_n156), .B(new_n157), .Z(new_n158));
  XNOR2_X1  g072(.A(new_n155), .B(new_n158), .ZN(G768gat));
  NOR2_X1   g073(.A1(new_n93), .A2(new_n103), .ZN(new_n160));
  OAI21_X1  g074(.A(G447gat), .B1(new_n93), .B2(new_n103), .ZN(new_n161));
  OAI21_X1  g075(.A(G1gat), .B1(new_n88), .B2(new_n161), .ZN(new_n162));
  NAND4_X1  g076(.A1(G29gat), .A2(G75gat), .A3(G80gat), .A4(G447gat), .ZN(new_n163));
  NOR3_X1   g077(.A1(new_n92), .A2(new_n163), .A3(G268gat), .ZN(new_n164));
  NOR3_X1   g078(.A1(new_n88), .A2(new_n91), .A3(new_n122), .ZN(new_n165));
  OAI21_X1  g079(.A(new_n165), .B1(new_n90), .B2(new_n127), .ZN(new_n166));
  OAI221_X1 g080(.A(new_n160), .B1(G17gat), .B2(G42gat), .C1(new_n88), .C2(new_n90), .ZN(new_n167));
  OAI21_X1  g081(.A(new_n166), .B1(new_n134), .B2(new_n167), .ZN(new_n168));
  INV_X1    g082(.A(new_n168), .ZN(new_n169));
  AOI221_X1 g083(.A(new_n164), .B1(G153gat), .B2(new_n162), .C1(G126gat), .C2(new_n168), .ZN(new_n170));
  NOR2_X1   g084(.A1(new_n111), .A2(new_n170), .ZN(new_n171));
  INV_X1    g085(.A(new_n171), .ZN(new_n172));
  AND2_X1   g086(.A1(new_n111), .A2(new_n170), .ZN(new_n173));
  OR2_X1    g087(.A1(new_n171), .A2(new_n173), .ZN(new_n174));
  NOR2_X1   g088(.A1(new_n117), .A2(new_n173), .ZN(new_n175));
  AOI221_X1 g089(.A(new_n113), .B1(new_n117), .B2(new_n174), .C1(new_n172), .C2(new_n175), .ZN(new_n176));
  NOR2_X1   g090(.A1(new_n114), .A2(new_n174), .ZN(new_n177));
  NOR2_X1   g091(.A1(new_n115), .A2(new_n172), .ZN(new_n178));
  NAND4_X1  g092(.A1(G42gat), .A2(G72gat), .A3(G73gat), .A4(new_n138), .ZN(new_n179));
  INV_X1    g093(.A(new_n179), .ZN(new_n180));
  AOI22_X1  g094(.A1(G255gat), .A2(G267gat), .B1(G121gat), .B2(G210gat), .ZN(new_n181));
  OAI221_X1 g095(.A(new_n181), .B1(new_n111), .B2(new_n179), .C1(new_n116), .C2(new_n170), .ZN(new_n182));
  OR4_X1    g096(.A1(new_n178), .A2(new_n182), .A3(new_n177), .A4(new_n176), .ZN(G850gat));
  AOI22_X1  g097(.A1(G106gat), .A2(G210gat), .B1(G183gat), .B2(new_n180), .ZN(new_n184));
  AOI221_X1 g098(.A(new_n164), .B1(G143gat), .B2(new_n162), .C1(G111gat), .C2(new_n168), .ZN(new_n185));
  NOR2_X1   g099(.A1(new_n171), .A2(new_n175), .ZN(new_n186));
  INV_X1    g100(.A(new_n186), .ZN(new_n187));
  AOI221_X1 g101(.A(new_n164), .B1(G146gat), .B2(new_n162), .C1(G116gat), .C2(new_n168), .ZN(new_n188));
  AND2_X1   g102(.A1(new_n109), .A2(new_n188), .ZN(new_n189));
  AOI221_X1 g103(.A(new_n164), .B1(G149gat), .B2(new_n162), .C1(G121gat), .C2(new_n168), .ZN(new_n190));
  AND2_X1   g104(.A1(new_n110), .A2(new_n190), .ZN(new_n191));
  NOR2_X1   g105(.A1(new_n189), .A2(new_n191), .ZN(new_n192));
  NOR2_X1   g106(.A1(new_n109), .A2(new_n188), .ZN(new_n193));
  INV_X1    g107(.A(new_n193), .ZN(new_n194));
  NOR2_X1   g108(.A1(new_n110), .A2(new_n190), .ZN(new_n195));
  INV_X1    g109(.A(new_n195), .ZN(new_n196));
  OAI21_X1  g110(.A(new_n194), .B1(new_n189), .B2(new_n196), .ZN(new_n197));
  AOI21_X1  g111(.A(new_n197), .B1(new_n187), .B2(new_n192), .ZN(new_n198));
  AND2_X1   g112(.A1(new_n108), .A2(new_n185), .ZN(new_n199));
  NOR2_X1   g113(.A1(new_n108), .A2(new_n185), .ZN(new_n200));
  INV_X1    g114(.A(new_n200), .ZN(new_n201));
  NOR2_X1   g115(.A1(G237gat), .A2(new_n201), .ZN(new_n202));
  OAI22_X1  g116(.A1(new_n113), .A2(new_n198), .B1(new_n199), .B2(new_n202), .ZN(new_n203));
  NOR2_X1   g117(.A1(new_n198), .A2(new_n199), .ZN(new_n204));
  OAI211_X1 g118(.A(new_n114), .B(new_n201), .C1(new_n113), .C2(new_n204), .ZN(new_n205));
  NAND2_X1  g119(.A1(new_n203), .A2(new_n205), .ZN(new_n206));
  OAI211_X1 g120(.A(new_n184), .B(new_n206), .C1(new_n116), .C2(new_n185), .ZN(G863gat));
  NOR2_X1   g121(.A1(new_n189), .A2(new_n193), .ZN(new_n208));
  OAI21_X1  g122(.A(new_n196), .B1(new_n186), .B2(new_n191), .ZN(new_n209));
  NOR2_X1   g123(.A1(new_n208), .A2(new_n209), .ZN(new_n210));
  AOI211_X1 g124(.A(new_n113), .B(new_n210), .C1(new_n208), .C2(new_n209), .ZN(new_n211));
  AND2_X1   g125(.A1(G228gat), .A2(new_n208), .ZN(new_n212));
  NOR2_X1   g126(.A1(new_n115), .A2(new_n194), .ZN(new_n213));
  AOI22_X1  g127(.A1(G111gat), .A2(G210gat), .B1(G255gat), .B2(G259gat), .ZN(new_n214));
  OAI221_X1 g128(.A(new_n214), .B1(new_n109), .B2(new_n179), .C1(new_n116), .C2(new_n188), .ZN(new_n215));
  OR4_X1    g129(.A1(new_n213), .A2(new_n215), .A3(new_n212), .A4(new_n211), .ZN(G864gat));
  AOI222_X1 g130(.A1(G195gat), .A2(new_n180), .B1(G116gat), .B2(G210gat), .C1(G255gat), .C2(G260gat), .ZN(new_n217));
  AOI21_X1  g131(.A(new_n191), .B1(new_n115), .B2(new_n195), .ZN(new_n218));
  NOR2_X1   g132(.A1(new_n113), .A2(new_n186), .ZN(new_n219));
  OAI21_X1  g133(.A(G219gat), .B1(new_n186), .B2(new_n191), .ZN(new_n220));
  NAND3_X1  g134(.A1(new_n114), .A2(new_n196), .A3(new_n220), .ZN(new_n221));
  OAI21_X1  g135(.A(new_n221), .B1(new_n218), .B2(new_n219), .ZN(new_n222));
  OAI211_X1 g136(.A(new_n217), .B(new_n222), .C1(new_n116), .C2(new_n190), .ZN(G865gat));
  OR2_X1    g137(.A1(new_n92), .A2(new_n161), .ZN(new_n224));
  NOR3_X1   g138(.A1(new_n88), .A2(new_n163), .A3(G268gat), .ZN(new_n225));
  AOI21_X1  g139(.A(new_n225), .B1(G8gat), .B2(G138gat), .ZN(new_n226));
  OAI221_X1 g140(.A(new_n226), .B1(new_n99), .B2(new_n224), .C1(new_n95), .C2(new_n169), .ZN(new_n227));
  INV_X1    g141(.A(new_n227), .ZN(new_n228));
  NOR2_X1   g142(.A1(G159gat), .A2(new_n227), .ZN(new_n229));
  NOR2_X1   g143(.A1(new_n104), .A2(new_n228), .ZN(new_n230));
  INV_X1    g144(.A(new_n230), .ZN(new_n231));
  OAI22_X1  g145(.A1(new_n100), .A2(new_n224), .B1(new_n91), .B2(new_n98), .ZN(new_n232));
  AOI211_X1 g146(.A(new_n232), .B(new_n225), .C1(G96gat), .C2(new_n168), .ZN(new_n233));
  INV_X1    g147(.A(new_n233), .ZN(new_n234));
  OAI22_X1  g148(.A1(new_n101), .A2(new_n224), .B1(new_n88), .B2(new_n98), .ZN(new_n235));
  AOI211_X1 g149(.A(new_n235), .B(new_n225), .C1(G101gat), .C2(new_n168), .ZN(new_n236));
  NAND2_X1  g150(.A1(new_n106), .A2(new_n236), .ZN(new_n237));
  OAI21_X1  g151(.A(new_n237), .B1(G165gat), .B2(new_n234), .ZN(new_n238));
  NOR2_X1   g152(.A1(new_n105), .A2(new_n233), .ZN(new_n239));
  INV_X1    g153(.A(new_n239), .ZN(new_n240));
  AOI21_X1  g154(.A(new_n225), .B1(G138gat), .B2(G152gat), .ZN(new_n241));
  OAI221_X1 g155(.A(new_n241), .B1(new_n102), .B2(new_n224), .C1(new_n97), .C2(new_n169), .ZN(new_n242));
  NOR2_X1   g156(.A1(G177gat), .A2(new_n242), .ZN(new_n243));
  NOR2_X1   g157(.A1(new_n200), .A2(new_n204), .ZN(new_n244));
  NOR2_X1   g158(.A1(new_n243), .A2(new_n244), .ZN(new_n245));
  NAND2_X1  g159(.A1(G177gat), .A2(new_n242), .ZN(new_n246));
  OAI21_X1  g160(.A(new_n246), .B1(new_n106), .B2(new_n236), .ZN(new_n247));
  NOR3_X1   g161(.A1(new_n239), .A2(new_n247), .A3(new_n245), .ZN(new_n248));
  AOI21_X1  g162(.A(new_n248), .B1(new_n238), .B2(new_n240), .ZN(new_n249));
  INV_X1    g163(.A(new_n249), .ZN(new_n250));
  AOI21_X1  g164(.A(new_n229), .B1(new_n231), .B2(new_n250), .ZN(G866gat));
  OAI21_X1  g165(.A(new_n246), .B1(G177gat), .B2(new_n242), .ZN(new_n252));
  XNOR2_X1  g166(.A(new_n244), .B(new_n252), .ZN(new_n253));
  OAI21_X1  g167(.A(new_n116), .B1(new_n107), .B2(new_n115), .ZN(new_n254));
  AOI222_X1 g168(.A1(G101gat), .A2(G210gat), .B1(G177gat), .B2(new_n180), .C1(new_n242), .C2(new_n254), .ZN(new_n255));
  OAI221_X1 g169(.A(new_n255), .B1(new_n114), .B2(new_n252), .C1(new_n113), .C2(new_n253), .ZN(G874gat));
  NOR2_X1   g170(.A1(new_n229), .A2(new_n230), .ZN(new_n257));
  XNOR2_X1  g171(.A(new_n249), .B(new_n257), .ZN(new_n258));
  AOI22_X1  g172(.A1(G159gat), .A2(new_n180), .B1(G210gat), .B2(G268gat), .ZN(new_n259));
  OAI21_X1  g173(.A(new_n259), .B1(new_n116), .B2(new_n228), .ZN(new_n260));
  AOI21_X1  g174(.A(new_n260), .B1(G228gat), .B2(new_n257), .ZN(new_n261));
  OAI221_X1 g175(.A(new_n261), .B1(new_n115), .B2(new_n231), .C1(new_n113), .C2(new_n258), .ZN(G878gat));
  OAI21_X1  g176(.A(new_n240), .B1(G165gat), .B2(new_n234), .ZN(new_n263));
  OAI21_X1  g177(.A(new_n237), .B1(new_n245), .B2(new_n247), .ZN(new_n264));
  NOR2_X1   g178(.A1(new_n263), .A2(new_n264), .ZN(new_n265));
  AOI211_X1 g179(.A(new_n265), .B(new_n113), .C1(new_n263), .C2(new_n264), .ZN(new_n266));
  NOR2_X1   g180(.A1(new_n114), .A2(new_n263), .ZN(new_n267));
  NOR2_X1   g181(.A1(new_n115), .A2(new_n240), .ZN(new_n268));
  OAI222_X1 g182(.A1(new_n105), .A2(new_n179), .B1(new_n95), .B2(new_n112), .C1(new_n116), .C2(new_n233), .ZN(new_n269));
  OR4_X1    g183(.A1(new_n268), .A2(new_n269), .A3(new_n267), .A4(new_n266), .ZN(G879gat));
  OAI21_X1  g184(.A(new_n237), .B1(new_n106), .B2(new_n236), .ZN(new_n271));
  AOI21_X1  g185(.A(new_n245), .B1(G177gat), .B2(new_n242), .ZN(new_n272));
  NOR2_X1   g186(.A1(new_n271), .A2(new_n272), .ZN(new_n273));
  AOI211_X1 g187(.A(new_n273), .B(new_n113), .C1(new_n271), .C2(new_n272), .ZN(new_n274));
  NOR2_X1   g188(.A1(new_n114), .A2(new_n271), .ZN(new_n275));
  NOR3_X1   g189(.A1(new_n106), .A2(new_n236), .A3(new_n115), .ZN(new_n276));
  OAI222_X1 g190(.A1(new_n106), .A2(new_n179), .B1(new_n96), .B2(new_n112), .C1(new_n116), .C2(new_n236), .ZN(new_n277));
  OR4_X1    g191(.A1(new_n276), .A2(new_n277), .A3(new_n275), .A4(new_n274), .ZN(G880gat));
endmodule


